//! Port of `Webkul\Admin\Http\Controllers\Sales\TransactionController`.

use laravel::db::{self, col};
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Value, json};

use crate::admin::data_grids::sales::transactions::OrderTransactionDataGrid;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::sales::{Invoice, Order, OrderTransaction, Shipment};
use crate::sales::{invoices, orders};
use crate::support::translator::trans;
use crate::support::{core, php};

/// `admin.sales.transactions.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(OrderTransactionDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page(
        "admin.sales.transactions.index",
        // Only the methods paid outside the store: an online method is settled by its own
        // package, never recorded by hand.
        json!({ "paymentMethods": crate::payment::offline_methods().await? }),
    )
    .into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreTransaction {
    #[validate(required)]
    invoice_id: Value,
    #[validate(required)]
    payment_method: String,
    #[validate(required)]
    amount: Decimal,
}

/// `admin.sales.transactions.store`: records a payment against an unpaid invoice, which marks it
/// paid (and moves the order on) once the payments cover it.
pub async fn store(Valid(form): Valid<StoreTransaction>) -> laravel::Result<Response> {
    let invoice_id = core::config::display(&form.invoice_id);

    // A manual payment is recorded with a method registered as paid offline, as the form offers.
    if !crate::payment::is_offline(&form.payment_method) {
        return Err(laravel::validation::InvalidInput::new()
            .with(
                "payment_method",
                trans("validation.in", &[("attribute", "payment method")]),
            )
            .into());
    }

    let Some(invoice) = Invoice::query()
        .filter(Invoice::id.eq(invoice_id.parse::<u32>().unwrap_or_default()))
        .first()
        .await?
    else {
        return Ok(failure("invoice-missing"));
    };

    let amount = to_f64(&form.amount);
    let paid_before = paid_amount(invoice.id).await?;
    let base_grand_total = invoice.base_grand_total.as_ref().map(to_f64).unwrap_or_default();

    if invoice.state.as_deref() == Some(Invoice::STATUS_PAID) {
        return Ok(failure("already-paid"));
    }

    if amount + paid_before > base_grand_total {
        return Ok(failure("transaction-amount-exceeds"));
    }

    if amount <= 0.0 {
        return Ok(failure("transaction-amount-zero"));
    }

    let order_id = invoice.order_id.unwrap_or_default();
    let order = Order::find(order_id).await?;

    create!(OrderTransaction {
        transaction_id: transaction_id()?,
        r#type: form.payment_method.clone(),
        payment_method: form.payment_method.clone(),
        invoice_id: invoice.id,
        order_id,
        amount: form.amount.clone(),
        status: "paid",
        data: json!({ "paidAmount": form.amount }),
    })
    .await?;

    if paid_amount(invoice.id).await? >= base_grand_total {
        let shipped = Shipment::query()
            .filter(Shipment::order_id.eq(order_id))
            .first()
            .await?
            .is_some();

        if let Some(order) = &order {
            let status = if shipped {
                Order::STATUS_COMPLETED
            } else {
                Order::STATUS_PROCESSING
            };

            orders::update_order_status(order, Some(status)).await?;
        }

        invoices::update_state(&invoice, Invoice::STATUS_PAID).await?;
    }

    Ok(Json(json!({
        "message": trans("admin::app.sales.transactions.index.create.transaction-saved", &[]),
    }))
    .into_response())
}

/// `admin.sales.transactions.view`: the `TransactionResource` of the transaction.
pub async fn view_transaction(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let transaction = OrderTransaction::find_or_fail(id).await?;
    let core = core::load().await?;

    let payment_title = match transaction
        .payment_method
        .as_deref()
        .filter(|method| !method.is_empty())
    {
        Some(method) => json!(crate::payment::display_title(&core, method, None)),
        None => Value::Null,
    };

    let created_at = transaction.created_at.map(|created_at| {
        let zoned = created_at
            .in_tz(&php::timezone())
            .unwrap_or_else(|_| created_at.in_tz("UTC").expect("UTC"));

        php::date("d M Y", &zoned)
    });

    Ok(Json(json!({
        "data": {
            "id": transaction.id,
            "transaction_id": transaction.transaction_id,
            "order_id": transaction.order_id,
            "payment_title": payment_title,
            "amount": core.format_price(transaction.amount.as_ref().map(to_f64), None),
            "invoice_id": transaction.invoice_id,
            "status": transaction.status,
            "created_at": created_at,
        },
    })))
}

/// The sum of the invoice's transactions.
async fn paid_amount(invoice_id: u32) -> laravel::Result<f64> {
    let total: Option<Decimal> = db::table("order_transactions")
        .filter(col("invoice_id").eq(invoice_id))
        .sum("amount")
        .await?;

    Ok(total.as_ref().map(to_f64).unwrap_or_default())
}

/// `bin2hex(random_bytes(20))`.
fn transaction_id() -> laravel::Result<String> {
    let mut bytes = [0u8; 20];

    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| laravel::Error::msg("the system random source failed"))?;

    Ok(hex::encode(bytes))
}

fn to_f64(amount: &Decimal) -> f64 {
    amount.to_string().parse().unwrap_or_default()
}

/// A `400` with the message under `admin::app.sales.transactions.index.create`.
fn failure(key: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "message": trans(&format!("admin::app.sales.transactions.index.create.{key}"), &[]) })),
    )
        .into_response()
}
