use super::*;
use crate::{models::sales::Order, payment::gateways};
use laravel::{numeric::Decimal, time::Timestamp};
use orders::money;

pub(super) async fn read(order: &Order, revision: i64, code: &str) -> Result<Value> {
    let id = order.id;
    let base = order.base_currency_code.as_deref().unwrap_or(code);
    let balances = db::query!("SELECT paid,refunded FROM rr_order_balances WHERE order_id={id}")
        .select_one()
        .await?
        .ok_or_else(missing)?;
    let paid = balances.try_get::<Option<Decimal>>("paid")?.unwrap_or_default();
    let returned = balances.try_get::<Option<Decimal>>("refunded")?.unwrap_or_default();
    let due = order.grand_total.clone().unwrap_or_default();
    let outstanding = (&due - &paid).max(Decimal::default());
    let overpaid = (&paid - &due).max(Decimal::default());
    let mut items = Vec::new();
    for row in db::query!("SELECT * FROM rr_payment_entries WHERE order_id={id} ORDER BY created_at,id")
        .select()
        .await?
    {
        let text = |field: &str| row.try_get::<Option<String>>(field);
        let date = |field: &str| {
            row.try_get::<Option<Timestamp>>(field)
                .map(|d| d.map(|t| t.to_string()))
        };
        let counted = row.try_get::<bool>("counted")?;
        let refund = row.try_get::<bool>("refund")?;
        let method = text("method")?;
        let operation = text("operation")?;
        let provider = match operation.as_deref() {
            Some("paynow" | "przelewy24") => operation.as_deref(),
            _ => method.as_deref(),
        };
        let amount = row.try_get::<Option<Decimal>>("amount")?;
        let base_amount = row.try_get::<Option<Decimal>>("base_amount")?;
        items.push(json!({"id":text("id")?,"operator_transaction_id":text("operator_id")?,"provider":provider,
            "method":method,"operation":operation,"status":text("status")?,"reference":text("reference")?,
            "amount":amount.as_ref().map(|n|money(Some(n),code)).transpose()?,
            "base_amount":base_amount.as_ref().map(|n|money(Some(n),base)).transpose()?,
            "created_at":date("created_at")?,"confirmed_at":date("confirmed_at")?,
            "original_transaction_id":text("original_id")?,"confirmed_payment":counted&&!refund,"confirmed_refund":counted&&refund}));
    }
    let mut attempts=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id','pay_'||id,'state',state,'created_at',created_at) ORDER BY id),jsonb_build_array()) FROM rr_api_attempts WHERE order_id={id}")
        .scalar::<Value>().await?.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    for (provider, attempt) in gateways::attempts(id).await? {
        attempts.push(
            json!({"id":attempt.id,"state":attempt.state,"created_at":attempt.created_at.to_string(),
            "provider":provider,"operator_transaction_id":attempt.operator_id}),
        );
    }
    Ok(
        json!({"order_id":format!("ord_{id}"),"order_revision":revision,"items":items,"attempts":attempts,
        "due":money(Some(&due),code)?,"paid":money(Some(&paid),code)?,"refunded":money(Some(&returned),code)?,
        "outstanding":money(Some(&outstanding),code)?,"overpaid":money(Some(&overpaid),code)?}),
    )
}
