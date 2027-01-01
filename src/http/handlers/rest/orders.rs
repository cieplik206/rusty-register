use super::*;
use crate::{
    models::sales::{Order, OrderAddress, OrderItem},
    payment,
    sales::{invoices, order_items, orders, reservations, shipments},
    shipping::registry,
};
use laravel::{numeric::Decimal, time::Timestamp};

pub(super) fn money(value: Option<&Decimal>, code: &str) -> Result<Value> {
    let scale = core::current().currency_by_code(code).map_or(2, |c| c.decimal);
    if scale > 4 {
        return Err(problem(409, "unsupported_precision"));
    }
    let amount = value.cloned().unwrap_or_default() * Decimal::from(i64::pow(10, scale));
    let minor = amount
        .round(0)
        .to_i64()
        .ok_or_else(|| problem(409, "amount_out_of_range"))?;
    if !(0..=9_007_199_254_740_991).contains(&minor) {
        return Err(problem(409, "amount_out_of_range"));
    }
    Ok(json!({"amount_minor":minor,"currency":code,"scale":scale}))
}

pub(super) async fn revision(ch: u32, id: u32) -> Result<i64> {
    Ok(
        db::query!("SELECT revision FROM rr_api_versions WHERE kind='order' AND channel_id={ch} AND resource_id={id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(1),
    )
}

/// Whether the shop holds more than the order is worth. Somebody has to send the rest back, or find out
/// what it was for, before the goods leave.
pub(super) async fn overpaid(id: u32) -> Result<bool> {
    Ok(db::query!(
        "SELECT coalesce(b.paid,0)-coalesce(b.refunded,0)>coalesce(o.grand_total,0) FROM rr_order_balances b JOIN orders o ON o.id=b.order_id WHERE o.id={id}"
    )
    .scalar::<bool>()
    .await?
        == Some(true))
}

fn instant(ctx: &Context, key: &str) -> Result<Option<Timestamp>> {
    ctx.q(key)
        .map(|x| x.parse::<Timestamp>().map_err(|_| invalid()))
        .transpose()
}

async fn summaries(ctx: &Context, id: Option<u32>) -> Result<Value> {
    let ch = ctx.channel;
    let number = ctx.q("number");
    let origin = ctx.q("origin");
    if origin.is_some_and(|s| !matches!(s, "unknown" | "storefront" | "admin" | "integration" | "historical")) {
        return Err(invalid());
    }
    let status = ctx.q("status");
    if status.is_some_and(|s| {
        !matches!(
            s,
            "pending" | "pending_payment" | "processing" | "completed" | "canceled" | "closed" | "fraud"
        )
    }) {
        return Err(invalid());
    }
    let from = instant(ctx, "placed_from")?;
    let until = instant(ctx, "placed_until")?;
    if from.zip(until).is_some_and(|(a, b)| a >= b) {
        return Err(invalid());
    }
    let pos = ctx.position()?.unwrap_or(Value::Null);
    let time = pos[0].as_str().map(|s| s.parse::<Timestamp>()).transpose()?;
    let tie = pos[1].as_i64().unwrap_or_default();
    let limit = ctx.limit()?;
    let take = limit as i64 + 1;
    let rows=db::query!("SELECT o.id,o.increment_id,o.origin,o.order_locale,o.payment_fee,o.base_payment_fee,
 coalesce(v.changed_at,o.updated_at,o.created_at) AS modified,
 (SELECT occurred_at FROM order_events WHERE order_id=o.id AND kind IN ('created','status_changed') ORDER BY id DESC LIMIT 1) AS status_at,coalesce(o.created_at,'epoch') AS placed,coalesce(o.status,'pending') AS state,
 coalesce(v.revision,1) AS revision,coalesce(o.order_currency_code,o.base_currency_code) AS currency,o.grand_total,
 CASE WHEN p.refunded>0 AND p.paid-p.refunded>=o.grand_total THEN 'paid'
 WHEN p.refunded>0 AND p.refunded>=o.grand_total THEN 'refunded'
 WHEN p.refunded>0 THEN 'partially_refunded'
 WHEN p.paid>0 AND p.paid>=o.grand_total THEN 'paid' WHEN p.paid>0 THEN 'partially_paid'
 WHEN a.state='unknown' THEN 'review' WHEN a.state IN ('pending','action_required') THEN 'pending'
 WHEN o.status='pending_payment' THEN 'pending' ELSE 'unpaid' END AS payment,
 CASE WHEN o.status='canceled' THEN 'canceled' WHEN f.physical=0 THEN 'not_required'
 WHEN f.sent>0 AND f.sent>=f.physical THEN 'shipped' WHEN f.sent>0 THEN 'partial' ELSE 'unfulfilled' END AS fulfillment
 FROM orders o LEFT JOIN rr_api_versions v ON v.channel_id=o.channel_id AND v.kind='order' AND v.resource_id=o.id
 LEFT JOIN rr_api_attempts a ON a.order_id=o.id
 LEFT JOIN rr_order_balances p ON p.order_id=o.id
 LEFT JOIN LATERAL (SELECT coalesce(sum(coalesce(qty_ordered,0)-coalesce(qty_canceled,0)),0) AS physical,coalesce(sum(qty_shipped),0) AS sent
 FROM order_items WHERE order_id=o.id AND parent_id IS NULL AND coalesce(type,'simple') NOT IN ('virtual','downloadable','booking')) f ON true
 WHERE o.channel_id={ch} AND ({origin}::text IS NULL OR o.origin={origin}) AND ({id}::bigint IS NULL OR o.id={id})
 AND ({number}::text IS NULL OR o.increment_id={number}) AND ({status}::text IS NULL OR o.status={status})
 AND ({from}::timestamptz IS NULL OR o.created_at>={from}) AND ({until}::timestamptz IS NULL OR o.created_at<{until})
 AND ({time}::timestamptz IS NULL OR (coalesce(o.created_at,'epoch'),o.id)<({time},{tie}))
 ORDER BY coalesce(o.created_at,'epoch') DESC,o.id DESC LIMIT {take}").select().await?;
    let more = rows.len() > limit;
    let mut items = Vec::new();
    let mut next = None;
    for r in rows.into_iter().take(limit) {
        let key: u32 = r.try_get("id")?;
        let placed = r.try_get::<Timestamp>("placed")?.to_string();
        let currency = r
            .try_get::<Option<String>>("currency")?
            .unwrap_or_else(|| core::current().current_currency_code());
        let total = money(r.try_get::<Option<Decimal>>("grand_total")?.as_ref(), &currency)?;
        let mut item = json!({"id":format!("ord_{key}"),"number":r.try_get::<String>("increment_id")?,"channel":ctx.code,
 "revision":r.try_get::<i64>("revision")?,"placed_at":placed,"status":r.try_get::<String>("state")?,
 "payment_state":r.try_get::<String>("payment")?,"fulfillment_state":r.try_get::<String>("fulfillment")?,"total":total});
        if ctx.direct() || ctx.op.write() {
            item["origin"] = json!(r.try_get::<String>("origin")?);
            item["locale"] = json!(r.try_get::<Option<String>>("order_locale")?);
            item["updated_at"] = json!(r.try_get::<Option<Timestamp>>("modified")?.map(|t| t.to_string()));
            item["status_changed_at"] = json!(r.try_get::<Option<Timestamp>>("status_at")?.map(|t| t.to_string()));
        }
        if id.is_some() {
            return Ok(item);
        }
        if more && items.len() + 1 == limit {
            next = Some(ctx.cursor(json!([placed, key]))?);
        }
        items.push(item);
    }
    if id.is_some() {
        return Err(missing());
    }
    Ok(json!({"items":items,"next_cursor":next}))
}

fn address(a: &OrderAddress, direct: bool) -> Value {
    let mut value = json!({"name":format!("{} {}",a.first_name,a.last_name),"street":a.address,"city":a.city,"postal_code":a.postcode,"country":a.country});
    if direct {
        let mut lines = a.address.lines();
        value["street_name"] = json!(lines.next());
        value["house_number"] = json!(lines.next());
        value["apartment_number"] = json!(lines.next());
        value["first_name"] = json!(a.first_name);
        value["last_name"] = json!(a.last_name);
        value["company_name"] = json!(a.company_name);
        value["vat_id"] = json!(a.vat_id);
        value["email"] = json!(a.email);
        value["state"] = json!(a.state);
    }
    if let Some(phone) = &a.phone {
        value["phone"] = json!(phone)
    }
    value
}

pub(super) async fn read(ctx: &Context) -> Result<Reply> {
    if ctx.op == Op::ListOrders {
        return Ok(ok(summaries(ctx, None).await?));
    }
    let id = ctx.id("order_id", "ord_")?;
    let ch = ctx.channel;
    if ctx.op == Op::ShowCustomerOrder {
        let owner = &ctx.actor;
        if db::query!("SELECT 1 FROM rr_api_attempts WHERE order_id={id} AND owner_key={owner}")
            .scalar::<i32>()
            .await?
            .is_none()
        {
            return Err(missing());
        }
    }
    let mut value = summaries(ctx, Some(id)).await?;
    let version = value["revision"].as_i64().ok_or_else(missing)?;
    if ctx
        .q("order_revision")
        .is_some_and(|s| s.parse::<i64>().ok() != Some(version))
    {
        return Err(problem(409, "order_revision_changed"));
    }
    let order = Order::query()
        .filter(Order::id.eq(id) & Order::channel_id.eq(ch))
        .first()
        .await?
        .ok_or_else(missing)?;
    match ctx.op {
        Op::ListReturns => value = returns::read(id, version).await?,
        Op::ListShipments => value = fulfillment::packages(ctx, id, version, None).await?,
        Op::ShowDocument => {
            let kind = ctx.param("kind")?;
            if !matches!(kind, "invoices" | "shipments" | "cancellations") {
                return Err(missing());
            }
            value = if ctx.direct() && kind == "shipments" {
                fulfillment::packages(ctx, id, version, Some(ctx.param("document_id")?)).await?
            } else {
                commands::document(ctx, kind, id, ctx.param("document_id")?).await?.data
            };
        }
        Op::Transactions => {
            value = transactions::read(
                &order,
                version,
                value["total"]["currency"].as_str().ok_or_else(invalid)?,
            )
            .await?
        }
        Op::ShowContact => {
            let bill = order.billing_address().first().await?.ok_or_else(missing)?;
            value = json!({"order_id":format!("ord_{id}"),"order_revision":version,"billing":address(&bill,ctx.direct()),"email":order.customer_email});
            if ctx.direct() {
                let extra = bill.additional.as_ref().unwrap_or(&Value::Null);
                value["buyer"] = json!({"first_name":order.customer_first_name,"last_name":order.customer_last_name,"email":order.customer_email,"phone":extra.get("buyer_phone").filter(|p| !p.is_null()).cloned().unwrap_or_else(||json!(bill.phone))});
                value["buyer_note"] = extra["buyer_note"].clone();
                value["invoice_requested"] = extra["invoice_requested"].clone();
                value["fulfillment_notes"]=db::query!("SELECT coalesce(jsonb_agg(comment ORDER BY id),jsonb_build_array()) FROM order_comments WHERE order_id={id}").scalar::<Value>().await?.unwrap_or(json!([]));
            }
            if let Some(shipping) = order.shipping_address().first().await? {
                value["shipping"] = address(&shipping, ctx.direct());
            }
        }
        _ => details(ctx, &order, &mut value).await?,
    }
    if revision(ch, id).await? != version {
        return Err(problem(409, "order_revision_changed"));
    }
    Ok(ok(value))
}

/// The options chosen for a line. A configurable product keys them by attribute code, other types list them.
fn choices(item: &OrderItem) -> Vec<(Option<&str>, &Value)> {
    match item.additional.as_ref().and_then(|a| a.get("attributes")) {
        Some(Value::Object(chosen)) => chosen.iter().map(|(code, a)| (Some(code.as_str()), a)).collect(),
        Some(Value::Array(chosen)) => chosen.iter().map(|a| (None, a)).collect(),
        _ => Vec::new(),
    }
}

/// A size or colour recorded with the sale, never one read from today's catalog.
fn trait_of<'a>(line: &'a OrderItem, sold: &'a OrderItem, code: &str) -> Option<&'a str> {
    choices(line)
        .into_iter()
        .find(|(chosen, _)| *chosen == Some(code))
        .and_then(|(_, a)| a["option_label"].as_str())
        .or_else(|| {
            [sold, line]
                .into_iter()
                .find_map(|i| i.additional.as_ref()?["traits"][code].as_str())
        })
}

fn delivery(order: &Order, additional: &Value) -> Value {
    let Some(method) = order.shipping_method.as_deref() else {
        return Value::Null;
    };
    let point = registry::selection(Some(method), additional)
        .and_then(|(carrier, _)| carrier.pickup_point(additional))
        .map(|p| json!({"id":p.id,"name":p.name,"address":p.address,"city":p.city,"description":p.description}));
    json!({"method":method,"carrier":registry::carrier_code(method),"title":order.shipping_title,"pickup_point":point,
        "expected_on":order.expected_delivery_on.map(|day| day.to_string())})
}

async fn details(ctx: &Context, order: &Order, v: &mut Value) -> Result<()> {
    let id = order.id;
    let method = order
        .payment()
        .first()
        .await?
        .map(|p| p.method)
        .unwrap_or_else(|| "unknown".into());
    let currency = v["total"]["currency"].as_str().ok_or_else(invalid)?.to_owned();
    let base = order.base_currency_code.as_deref().unwrap_or(&currency);
    let mut lines = Vec::new();
    let mut reserved = Vec::new();
    let all = order.all_items().order_by(OrderItem::id).get().await?;
    for i in &all {
        let line_id = i.parent_id.unwrap_or(i.id);
        if let Some(product) = i.product_id
            && !crate::product::types::is_composite(i.r#type.as_deref().unwrap_or_default())
        {
            reserved.push(json!({"order_line_id":format!("line_{line_id}"),"variant_id":format!("var_{product}"),"qty_reserved":i.qty_reserved,
 "basis":if i.qty_reserved.is_some(){"tracked"}else{"legacy"}}));
        }
        if i.parent_id.is_some() {
            continue;
        }
        let product = if i.r#type.as_deref() == Some("configurable") {
            all.iter()
                .find(|c| c.parent_id == Some(i.id))
                .and_then(|c| c.product_id)
        } else {
            i.product_id
        };
        let mut line = json!({"id":format!("line_{line_id}"),"variant_id":product.map(|p|format!("var_{p}")),"sku":i.sku,"name":i.name,
 "qty":i.qty_ordered,"qty_invoiced":i.qty_invoiced.unwrap_or_default(),"qty_shipped":i.qty_shipped.unwrap_or_default(),
 "qty_canceled":i.qty_canceled.unwrap_or_default(),"qty_refunded":i.qty_refunded.unwrap_or_default(),"gross":money(Some(&i.total_incl_tax),&currency)?});
        if ctx.direct() {
            let children = all.iter().filter(|c| c.parent_id == Some(i.id)).collect::<Vec<_>>();
            let sold = if i.r#type.as_deref() == Some("configurable") {
                children.first().copied().unwrap_or(i)
            } else {
                i
            };
            line["product_id"] = json!(i.product_id.map(|p| format!("prod_{p}")));
            line["sku"] = json!(sold.sku.as_ref().or(i.sku.as_ref()));
            line["ean"] = json!(
                sold.additional
                    .as_ref()
                    .and_then(|a| a.get("ean"))
                    .and_then(Value::as_str)
            );
            line["variant_name"] = json!(sold.name);
            line["variant_description"] = json!(
                choices(i)
                    .into_iter()
                    .map(|(code, a)| json!({"code":code,"label":a["attribute_name"],"value":a["option_label"]}))
                    .collect::<Vec<_>>()
            );
            line["size"] = json!(trait_of(i, sold, "size"));
            line["color"] = json!(trait_of(i, sold, "color"));
            line["qty_reserved"] = json!(sold.qty_reserved);
            line["vat_rate"] = json!(i.tax_percent.as_ref().map(ToString::to_string));
            line["amounts"] = amounts::line(i, &currency, false)?;
            line["base_amounts"] = amounts::line(i, base, true)?;
            line["components"]=json!(children.into_iter().map(|c|json!({"id":format!("line_{}",c.id),
                "variant_id":c.product_id.map(|p|format!("var_{p}")),"sku":c.sku,"qty":c.qty_ordered,"qty_reserved":c.qty_reserved,
                "ean":c.additional.as_ref().and_then(|a|a.get("ean")).and_then(Value::as_str)})).collect::<Vec<_>>());
        }
        lines.push(line);
    }
    v["lines"] = json!(lines);
    v["delivery_method"] = json!(order.shipping_method);
    let additional = order
        .shipping_address()
        .first()
        .await?
        .and_then(|a| a.additional)
        .unwrap_or(Value::Null);
    v["pickup_point_id"] =
        json!(registry::selection(order.shipping_method.as_deref(), &additional).and_then(|(_, s)| s.id));
    v["payment_method"] = json!(method);
    v["items_gross"] = money(Some(&order.sub_total_incl_tax), &currency)?;
    v["delivery_gross"] = money(Some(&order.shipping_amount_incl_tax), &currency)?;
    v["discount"] = money(order.discount_amount.as_ref(), &currency)?;
    v["tax_included"] = money(order.tax_amount.as_ref(), &currency)?;

    let refs = db::query!(
        "SELECT
 (SELECT payment_fee FROM orders WHERE id={id}) AS fee,
 (SELECT base_payment_fee FROM orders WHERE id={id}) AS base_fee,
 (SELECT jsonb_agg(jsonb_build_object('status',payload->>'status','at',occurred_at AT TIME ZONE 'UTC') ORDER BY id)
    FROM order_events WHERE order_id={id} AND kind IN ('created','status_changed')) AS history,
 (SELECT jsonb_agg(result->'data'->>'id' ORDER BY id) FROM rr_api_documents
    WHERE kind='cancellations' AND resource_id={id} AND channel_id=(SELECT channel_id FROM orders WHERE id={id})) AS cancellations,
 (SELECT jsonb_agg('doc_'||id ORDER BY id) FROM order_events WHERE order_id={id} AND kind='external' AND payload->>'topic'='document.available') AS documents,
 (SELECT jsonb_agg('ship_'||id ORDER BY id) FROM shipments WHERE order_id={id}) AS packages,
 (SELECT jsonb_agg('inv_'||id ORDER BY id) FROM invoices WHERE order_id={id}) AS bills,
 (SELECT jsonb_agg('pay_'||id ORDER BY id) FROM rr_api_attempts WHERE order_id={id}) AS attempts,
 (SELECT jsonb_agg('ref_'||id ORDER BY id) FROM refunds WHERE order_id={id}) AS refunds,
 (SELECT jsonb_agg('rma_'||id ORDER BY id) FROM rma WHERE order_id={id}) AS returns"
    )
    .select_one()
    .await?
    .ok_or_else(missing)?;
    let fee = refs.try_get::<Decimal>("fee")?;
    v["payment_fee"] = money(Some(&fee), &currency)?;
    if ctx.direct() {
        fulfillment::details(id, v).await?;
        v["customer"] = json!({"type":match order.is_guest {
            Some(true) => "guest",
            Some(false) if order.customer_id.is_some() => "account",
            _ => "unknown",
        },"id":order.customer_id.map(|c| format!("cus_{c}"))});
        v["currency"] = json!(order.order_currency_code);
        v["base_currency"] = json!(order.base_currency_code);
        v["delivery"] = delivery(order, &additional);
        v["pms_hold"] = reservations::of_order(id).await?;
        v["invoice_requested"] = order
            .billing_address()
            .first()
            .await?
            .and_then(|b| b.additional)
            .and_then(|a| a.get("invoice_requested").cloned())
            .unwrap_or_default();
        v["coupon"] = json!(order.coupon_code);
        v["applied_rule_ids"] = json!(order.applied_cart_rule_ids);
        v["totals"] = amounts::totals(order, &v["lines"], &currency, false, &fee)?;
        v["base_totals"] = amounts::totals(order, &v["lines"], base, true, &refs.try_get::<Decimal>("base_fee")?)?;
        for (key, col) in [
            ("status_history", "history"),
            ("cancellation_ids", "cancellations"),
            ("document_ids", "documents"),
        ] {
            v[key] = refs.try_get::<Option<Value>>(col)?.unwrap_or_else(|| json!([]));
        }
    }
    for (key, col) in [
        ("shipment_ids", "packages"),
        ("payment_attempt_ids", "attempts"),
        ("return_ids", "returns"),
        ("invoice_ids", "bills"),
        ("refund_ids", "refunds"),
    ] {
        if !ctx.op.admin() && matches!(key, "refund_ids" | "invoice_ids") {
            continue;
        }
        v[key] = refs.try_get::<Option<Value>>(col)?.unwrap_or_else(|| json!([]));
    }
    if ctx.direct()
        && let Some(ids) = v["payment_attempt_ids"].as_array_mut()
    {
        ids.extend(
            payment::gateways::attempts(id)
                .await?
                .into_iter()
                .map(|(_, a)| json!(a.id)),
        );
    }
    if ctx.op.admin() {
        let mut allowed = Vec::new();
        if ctx.can("orders:cancel")
            && v["payment_state"] == "unpaid"
            && order.can_cancel().await?
            && db::query!("SELECT NOT EXISTS(SELECT 1 FROM order_events WHERE order_id={id} AND kind='first_handover')")
                .scalar::<bool>()
                .await?
                == Some(true)
        {
            allowed.push("cancel")
        }
        if ctx.can("shipments:write")
            && !matches!(v["operational_state"].as_str(), Some("on_hold" | "waiting_for_stock"))
            && (v["payment_state"] == "paid" || payment::is_offline(&method))
            && !overpaid(id).await?
            && reservations::blocks_fulfillment(id).await?.is_none()
            && order.can_ship().await?
        {
            allowed.push("ship")
        }
        if ctx.can("invoices:write") && order.can_invoice().await? {
            allowed.push("invoice")
        }
        if matches!(v["origin"].as_str(), Some("historical" | "unknown")) {
            allowed.clear();
        }
        v["allowed_actions"] = json!(allowed);
        v["reservation_lines"] = json!(reserved);
    }
    Ok(())
}

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    use crate::sales::{
        invoices::{NewInvoice, NewInvoiceItems},
        shipments::{NewShipment, NewShipmentItems},
    };
    let id = ctx.id("order_id", "ord_")?;
    let ch = ctx.channel;
    let order = Order::query()
        .filter(Order::id.eq(id) & Order::channel_id.eq(ch))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(missing)?;
    let order = orders::lock(order.id).await?;
    let snapshot = summaries(ctx, Some(id)).await?;
    if snapshot["revision"] != ctx.body["expected_revision"] {
        return Err(problem(409, "order_revision_changed"));
    }
    if snapshot["origin"] == "historical" {
        return Err(problem(409, "historical_order"));
    }
    if matches!(ctx.op, Op::ReturnDecision | Op::Restock) {
        return returns::write(ctx, id).await;
    }
    // Nothing proves that this sale still waits for this shop, so an integration may not act on it.
    if snapshot["origin"] == "unknown" {
        return Err(problem(409, "unknown_origin"));
    }
    if ctx.op == Op::Advance && !matches!(order.status.as_deref(), Some("canceled" | "closed" | "fraud")) {
        return fulfillment::advance(ctx, &order, &snapshot).await;
    }
    if matches!(
        order.status.as_deref(),
        Some("canceled" | "closed" | "fraud" | "completed")
    ) {
        return Err(problem(409, "order_locked"));
    }
    if matches!(ctx.op, Op::ShipLines | Op::PrepareShipment)
        && db::query!("SELECT stage FROM rr_fulfillment WHERE order_id={id}")
            .scalar::<Option<String>>()
            .await?
            .flatten()
            .is_some_and(|s| matches!(s.as_str(), "on_hold" | "waiting_for_stock"))
    {
        return Err(problem(409, "shipment_on_hold"));
    }
    if ctx.op == Op::ShipLines && overpaid(id).await? {
        return Err(problem(409, "overpayment_unsettled"));
    }
    if matches!(ctx.op, Op::ShipLines | Op::PrepareShipment) {
        fulfillment::ensure_reserved(id).await?;
    }
    if ctx.op == Op::PrepareShipment {
        return fulfillment::prepare(ctx, &order).await;
    }
    let mut items = Vec::new();
    let mut sum = 0i32;
    for line in ctx.body["lines"].as_array().ok_or_else(invalid)? {
        let item = parse_id(line["order_line_id"].as_str().ok_or_else(invalid)?, "line_")?;
        let qty = line["qty"].as_i64().ok_or_else(invalid)? as i32;
        sum = sum.checked_add(qty).ok_or_else(invalid)?;
        let model = order
            .items()
            .filter(OrderItem::id.eq(item))
            .first()
            .await?
            .ok_or_else(missing)?;
        let maximum = match ctx.op {
            Op::CancelLines => model.qty_to_cancel().min(
                model.qty_ordered.unwrap_or_default()
                    - model.qty_shipped.unwrap_or_default()
                    - model.qty_canceled.unwrap_or_default(),
            ),
            Op::ShipLines => model.qty_to_ship(),
            _ => model.qty_to_invoice(),
        };
        if qty > maximum {
            return Err(problem(409, "invalid_quantity"));
        }
        items.push((item, qty))
    }
    if ctx.op == Op::CancelLines && reservations::is_open(id).await? {
        let whole = order.items().get().await?.iter().all(|line| {
            let asked: i32 = items
                .iter()
                .filter(|(item, _)| *item == line.id)
                .map(|(_, qty)| qty)
                .sum();
            asked == line.qty_to_cancel()
        });
        if !whole {
            return Err(problem(409, "reservation_indivisible"));
        }
    }
    let (name, doc) = match ctx.op {
        Op::CancelLines => {
            if db::query!("SELECT EXISTS(SELECT 1 FROM order_events WHERE order_id={id} AND kind='first_handover')")
                .scalar::<bool>()
                .await?
                == Some(true)
            {
                return Err(problem(409, "already_dispatched"));
            }
            if snapshot["payment_state"] != "unpaid" || !order.can_cancel().await? {
                return Err(problem(409, "cancellation_unavailable"));
            }
            crate::events::OrderCanceling { order: order.clone() }
                .dispatch()
                .await?;
            for (line, qty) in items {
                let item = order.items().filter(OrderItem::id.eq(line)).first_or_fail().await?;
                if !item.can_cancel(false).await? {
                    return Err(problem(409, "cancellation_unavailable"));
                }
                order_items::cancel(&item, qty).await?;
                if qty == item.qty_to_cancel() {
                    crate::sales::downloadable_link_purchased::update_status(&item, "expired").await?;
                }
            }
            orders::update_order_status(&order, None).await?;
            crate::events::OrderCanceled {
                order: Order::find_or_fail(id).await?,
            }
            .dispatch()
            .await?;
            ("cancellations", format!("cancel_{}", random_id()?))
        }
        Op::ShipLines => {
            let source = parse_id(ctx.string("source_id")?, "src_")?;
            let vendor = parse_id(ctx.string("vendor_id")?, "vendor_")?;
            inventory::isolated_source(ch, source).await?;
            let method = order.payment().first().await?.map(|p| p.method).unwrap_or_default();
            if vendor != 0
                || !order.can_ship().await?
                || (snapshot["payment_state"] != "paid" && !payment::is_offline(&method))
            {
                return Err(problem(409, "shipment_unavailable"));
            }
            let prep = fulfillment::check_package(ctx, id).await?;
            let package = shipments::create(
                NewShipment {
                    order_id: id,
                    vendor_id: Some(vendor),
                    shipment: NewShipmentItems {
                        source,
                        items: items.into_iter().map(|(i, q)| (i, vec![(source, q)])).collect(),
                        carrier_title: ctx.string("carrier")?.to_owned(),
                        track_number: ctx.body["tracking_number"].as_str().unwrap_or_default().to_owned(),
                    },
                },
                None,
            )
            .await?;
            fulfillment::issued(ctx, package.id, prep).await?;
            ("shipments", format!("ship_{}", package.id))
        }
        _ => {
            if !order.can_invoice().await? || ctx.string("series")? != "default" {
                return Err(problem(409, "invoice_unavailable"));
            }
            let state = if snapshot["payment_state"] == "paid" {
                "paid"
            } else {
                "pending"
            };
            let invoice = invoices::create(
                NewInvoice {
                    order_id: id,
                    invoice: NewInvoiceItems { items },
                },
                Some(state),
                None,
            )
            .await?;
            ("invoices", format!("inv_{}", invoice.id))
        }
    };
    Ok(created(
        json!({"id":doc,"order_id":format!("ord_{id}"),"order_revision":revision(ch,id).await?,
 "reference":ctx.body["reference"],"lines":ctx.body["lines"]}),
        format!("/api/v1/admin/orders/ord_{id}/{name}/{doc}"),
    ))
}
