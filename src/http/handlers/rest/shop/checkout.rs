use super::*;
use crate::{
    cms::documents,
    sales::{order_creation, transformers},
    shop::resources::cart::quote_resource,
};

pub(super) async fn confirm(
    ctx: &Context,
    cart: &Cart,
    revision: i64,
    locale: &str,
    previous: Option<String>,
    expiry: Option<i64>,
) -> Result<Reply> {
    let placing = ctx.op == Op::PlaceOrder;
    let quote = if placing {
        cart.collect_with_method(None, true).await?
    } else {
        cart.quote().await?
    }
    .ok_or_else(missing)?;
    let model = &quote.cart;
    let id = model.id;
    let fresh = quote_resource(&quote, None).await?;
    if fresh["charge_is_current"] != true {
        return Err(problem(409, "shipping_unavailable"));
    }
    let method = fresh["payment_method"]
        .as_str()
        .ok_or_else(|| problem(409, "payment_unavailable"))?;
    if !payment::is_available(cart, method).await? {
        return Err(problem(409, "payment_unavailable"));
    }
    if quote.items.is_empty()
        || model.billing_address().first().await?.is_none()
        || model.items().count().await? as usize != quote.items.len()
        || !cart.have_minimum_order_amount().await?
    {
        return Err(problem(409, "cart_incomplete"));
    }
    let docs = documents::required(ctx.channel, locale).await?;
    let accepted = json!(docs.iter().map(|d| d.version.id).collect::<Vec<_>>());
    let terms = hash(&json!([locale, accepted]).to_string());
    let fingerprint = hash(&json!([fresh["quote_version"], terms, revision, id]).to_string());
    let current = previous.as_ref() == Some(&fingerprint) && expiry.is_some_and(|v| v > now());
    let until = if current {
        expiry.unwrap_or_default()
    } else {
        now() + 600
    };
    let mut output = as_quote(&quote, revision, locale, &fresh, &terms, &fingerprint, until)?;
    output["documents"]=json!(docs.iter().map(|doc|json!({"role":doc.role,"version":doc.version.number,"title":doc.version.content["page_title"],"html":doc.version.content["html_content"]})).collect::<Vec<_>>());
    if !placing {
        db::query!("UPDATE rr_api_carts SET quote_hash={fingerprint},valid_until={until} WHERE cart_id={id}")
            .statement()
            .await?;
        return Ok(ok(output));
    }
    if !current || ctx.body["quote_version"] != fingerprint || ctx.body["accepted_terms_version"] != terms {
        return Err(Problem {
            status: 409,
            code: "quote_changed",
            extra: json!({"quote":output}),
        }
        .into());
    }
    if cart.has_error().await? {
        return Err(problem(409, "out_of_stock"));
    }
    documents::prepare_cart(model, locale, Some(&accepted)).await?;
    let mut data = transformers::order_resource(model).await?;
    data["order_locale"] = json!(locale);
    if data["payment"]["method"] != method {
        return Err(problem(409, "payment_unavailable"));
    }
    if let Some((_, choice)) = registry::selection(
        model.shipping_method.as_deref(),
        &fresh["shipping_address"]["additional"],
    ) {
        let point = ctx.point.clone().ok_or_else(|| problem(409, "pickup_changed"))?;
        let mut additional = fresh["shipping_address"]["additional"].clone();
        additional[choice.key] = point;
        let checked = registry::selection(model.shipping_method.as_deref(), &additional).and_then(|(_, sel)| sel.id);
        if checked.is_none() || checked != choice.id {
            return Err(problem(409, "pickup_changed"));
        }
        data["shipping_address"]["additional"] = additional;
    }
    let ch = ctx.channel;
    if db::query!("SELECT EXISTS(SELECT 1 FROM channel_inventory_sources a JOIN channel_inventory_sources b USING(inventory_source_id)
 WHERE a.channel_id={ch} AND b.channel_id<>{ch})").scalar::<bool>().await?==Some(true){return Err(problem(409,"shared_source"))}
    let order = Box::pin(order_creation::create(&data)).await?;
    let oid = order.id;
    let owner = &ctx.actor;
    let state = if payment::is_offline(method) {
        "offline"
    } else {
        "pending"
    };
    let attempt =
        db::query!("INSERT INTO rr_api_attempts(order_id,owner_key,state) VALUES({oid},{owner},{state}) RETURNING id")
            .scalar::<i64>()
            .await?
            .ok_or_else(missing)?;
    db::query!("UPDATE rr_api_carts SET order_id={oid} WHERE cart_id={id}")
        .statement()
        .await?;
    cart.deactivate_cart().await?;
    Ok(created(
        json!({"order_id":format!("ord_{oid}"),"number":order.increment_id,"revision":orders::revision(ch,oid).await?,
 "payment_attempt_id":format!("pay_{attempt}")}),
        format!("/api/v1/shop/orders/ord_{oid}"),
    ))
}

fn as_quote(
    quote: &Quote,
    revision: i64,
    locale: &str,
    fresh: &Value,
    terms: &str,
    fingerprint: &str,
    until: i64,
) -> Result<Value> {
    let model = &quote.cart;
    let code = model.cart_currency_code.as_deref().ok_or_else(invalid)?;
    let lines = view(model, revision, locale, &quote.items)?;
    Ok(
        json!({"cart_id":lines["id"],"revision":revision,"quote_version":fingerprint,"terms_version":terms,"expires_at":timestamp(until)?,
 "lines":lines["lines"],"payment_method":fresh["payment_method"],"pickup_point_id":fresh["delivery_selection"],
 "delivery_offer_id":model.shipping_method,"items_gross":money(Some(&model.sub_total_incl_tax),code)?,
 "discount":money(model.discount_amount.as_ref(),code)?,"delivery_gross":money(Some(&model.shipping_amount_incl_tax),code)?,
 "payment_fee":money(None,code)?,"tax_included":money(model.tax_total.as_ref(),code)?,"total":money(model.grand_total.as_ref(),code)?}),
    )
}

pub(super) async fn start(ctx: &Context, reply: &Value) -> Result<()> {
    let oid = parse_id(reply["order_id"].as_str().ok_or_else(invalid)?, "ord_")?;
    let actor = &ctx.actor;
    // Claim before calling a payment provider. A timeout cannot authorise a second debit.
    let claimed = db::query!(
        "UPDATE rr_api_attempts SET state='unknown' WHERE order_id={oid} AND state='pending' AND owner_key={actor}"
    )
    .update()
    .await?;
    if claimed == 0 {
        return Ok(());
    }
    let order = Order::find_or_fail(oid).await?;
    let Some(method) = order.payment().first().await? else {
        return Ok(());
    };
    let Some(gateway) = payment::gateways::find(&method.method) else {
        return Ok(());
    };
    if let Ok(url) = gateway.checkout_redirect(&order).await
        && url::Url::parse(&url).is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some())
    {
        db::query!("UPDATE rr_api_attempts SET state='action_required',action_url={url} WHERE order_id={oid} AND state='unknown'").statement().await?;
    }
    Ok(())
}

pub(super) async fn attempt(ctx: &Context) -> Result<Reply> {
    let aid = ctx.id("attempt_id", "pay_")?;
    let owner = &ctx.actor;
    let ch = ctx.channel;
    let row=db::query!("SELECT o.id,a.state,a.action_url,o.status, EXISTS(SELECT 1 FROM order_transactions t WHERE t.order_id=o.id
 AND lower(t.status) IN ('paid','success','completed','captured','settled','payment_captured') AND t.amount>=o.grand_total
 AND t.transaction_id<>'' AND lower(coalesce(t.type,'')) NOT IN ('refund','refunds','chargeback')) AS paid
 FROM rr_api_attempts a JOIN orders o ON o.id=a.order_id WHERE o.channel_id={ch} AND a.id={aid} AND a.owner_key={owner}").select_one().await?.ok_or_else(missing)?;
    let id: u32 = row.try_get("id")?;
    let state = if row.try_get::<bool>("paid")? {
        "paid".to_owned()
    } else if matches!(
        row.try_get::<Option<String>>("status")?.as_deref(),
        Some("canceled" | "closed" | "fraud")
    ) {
        "expired".to_owned()
    } else {
        row.try_get::<String>("state")?
    };
    let mut result = json!({"id":format!("pay_{aid}"),"state":state,"order_id":format!("ord_{id}")});
    if state == "action_required" {
        result["action_url"] = json!(row.try_get::<String>("action_url")?)
    }
    Ok(ok(result))
}
