use super::*;
use crate::{
    models::sales::{Order, OrderAddress},
    payment,
    sales::{invoices, order_items, orders, shipments},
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

fn instant(ctx: &Context, key: &str) -> Result<Option<Timestamp>> {
    ctx.q(key)
        .map(|x| x.parse::<Timestamp>().map_err(|_| invalid()))
        .transpose()
}

async fn summaries(ctx: &Context, id: Option<u32>) -> Result<Value> {
    let ch = ctx.channel;
    let number = ctx.q("number");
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
    let rows=db::query!("SELECT o.id,o.increment_id,coalesce(o.created_at,'epoch') AS placed,coalesce(o.status,'pending') AS state,
 coalesce(v.revision,1) AS revision,coalesce(o.order_currency_code,o.base_currency_code) AS currency,o.grand_total,
 CASE WHEN o.grand_total_refunded>0 AND o.grand_total_refunded>=o.grand_total THEN 'refunded'
 WHEN o.grand_total_refunded>0 THEN 'partially_refunded'
 WHEN p.paid>0 AND p.paid>=o.grand_total THEN 'paid' WHEN p.paid>0 THEN 'partially_paid'
 WHEN a.state='unknown' THEN 'review' WHEN a.state IN ('pending','action_required') THEN 'pending'
 WHEN o.status='pending_payment' THEN 'pending' ELSE 'unpaid' END AS payment,
 CASE WHEN o.status='canceled' THEN 'canceled' WHEN f.physical=0 THEN 'not_required'
 WHEN f.sent>0 AND f.sent>=f.physical THEN 'shipped' WHEN f.sent>0 THEN 'partial' ELSE 'unfulfilled' END AS fulfillment
 FROM orders o LEFT JOIN rr_api_versions v ON v.channel_id=o.channel_id AND v.kind='order' AND v.resource_id=o.id
 LEFT JOIN rr_api_attempts a ON a.order_id=o.id
 LEFT JOIN LATERAL (SELECT sum(d.amount) AS paid FROM
  (SELECT DISTINCT ON (payment_method,transaction_id) amount FROM order_transactions
   WHERE order_id=o.id AND amount>0 AND transaction_id<>'' AND lower(coalesce(type,'')) NOT IN ('refund','refunds','chargeback')
   AND lower(status) IN ('paid','success','completed','captured','settled','payment_captured') ORDER BY payment_method,transaction_id,id DESC) d) p ON true
 LEFT JOIN LATERAL (SELECT coalesce(sum(coalesce(qty_ordered,0)-coalesce(qty_canceled,0)),0) AS physical,coalesce(sum(qty_shipped),0) AS sent
 FROM order_items WHERE order_id=o.id AND parent_id IS NULL AND coalesce(type,'simple') NOT IN ('virtual','downloadable','booking')) f ON true
 WHERE o.channel_id={ch} AND ({id}::bigint IS NULL OR o.id={id})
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
        let item = json!({"id":format!("ord_{key}"),"number":r.try_get::<String>("increment_id")?,"channel":ctx.code,
 "revision":r.try_get::<i64>("revision")?,"placed_at":placed,"status":r.try_get::<String>("state")?,
 "payment_state":r.try_get::<String>("payment")?,"fulfillment_state":r.try_get::<String>("fulfillment")?,"total":total});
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

fn address(a: OrderAddress) -> Value {
    let mut value = json!({"name":format!("{} {}",a.first_name,a.last_name),"street":a.address,"city":a.city,"postal_code":a.postcode,"country":a.country});
    if let Some(phone) = a.phone {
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
        Op::ShowDocument => {
            let kind = ctx.param("kind")?;
            if !matches!(kind, "invoices" | "shipments" | "cancellations") {
                return Err(missing());
            }
            value = commands::document(ctx, kind, id, ctx.param("document_id")?).await?.data;
        }
        Op::ShowContact => {
            let bill = order.billing_address().first().await?.ok_or_else(missing)?;
            value = json!({"order_id":format!("ord_{id}"),"order_revision":version,"billing":address(bill),"email":order.customer_email});
            if let Some(shipping) = order.shipping_address().first().await? {
                value["shipping"] = address(shipping);
            }
        }
        _ => details(ctx, &order, &mut value).await?,
    }
    if revision(ch, id).await? != version {
        return Err(problem(409, "order_revision_changed"));
    }
    Ok(ok(value))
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
    let mut lines = Vec::new();
    let mut reserved = Vec::new();
    let all = order
        .all_items()
        .order_by(crate::models::sales::OrderItem::id)
        .get()
        .await?;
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
        lines.push(json!({"id":format!("line_{line_id}"),"variant_id":product.map(|p|format!("var_{p}")),"sku":i.sku,"name":i.name,
 "qty":i.qty_ordered,"qty_invoiced":i.qty_invoiced.unwrap_or_default(),"qty_shipped":i.qty_shipped.unwrap_or_default(),
 "qty_canceled":i.qty_canceled.unwrap_or_default(),"qty_refunded":i.qty_refunded.unwrap_or_default(),"gross":money(Some(&i.total_incl_tax),&currency)?}));
    }
    v["lines"] = json!(lines);
    v["delivery_method"] = json!(order.shipping_method);
    let additional = order
        .shipping_address()
        .first()
        .await?
        .and_then(|a| a.additional)
        .unwrap_or(Value::Null);
    v["pickup_point_id"] = json!(
        crate::shipping::registry::selection(order.shipping_method.as_deref(), &additional).and_then(|(_, s)| s.id)
    );
    v["payment_method"] = json!(method);
    v["items_gross"] = money(Some(&order.sub_total_incl_tax), &currency)?;
    v["delivery_gross"] = money(Some(&order.shipping_amount_incl_tax), &currency)?;
    v["discount"] = money(order.discount_amount.as_ref(), &currency)?;
    v["tax_included"] = money(order.tax_amount.as_ref(), &currency)?;
    v["payment_fee"] = money(None, &currency)?;
    let refs = db::query!(
        "SELECT
 (SELECT jsonb_agg('ship_'||id ORDER BY id) FROM shipments WHERE order_id={id}) AS packages,
 (SELECT jsonb_agg('inv_'||id ORDER BY id) FROM invoices WHERE order_id={id}) AS bills,
 (SELECT jsonb_agg('pay_'||id ORDER BY id) FROM rr_api_attempts WHERE order_id={id}) AS attempts,
 (SELECT jsonb_agg('ref_'||id ORDER BY id) FROM refunds WHERE order_id={id}) AS refunds,
 (SELECT jsonb_agg('rma_'||id ORDER BY id) FROM rma WHERE order_id={id}) AS returns"
    )
    .select_one()
    .await?
    .ok_or_else(missing)?;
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
    if ctx.op.admin() {
        let mut allowed = Vec::new();
        if ctx.can("orders:cancel") && v["payment_state"] == "unpaid" && order.can_cancel().await? {
            allowed.push("cancel")
        }
        if ctx.can("shipments:write")
            && (v["payment_state"] == "paid" || payment::is_offline(&method))
            && order.can_ship().await?
        {
            allowed.push("ship")
        }
        if ctx.can("invoices:write") && order.can_invoice().await? {
            allowed.push("invoice")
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
    if matches!(
        order.status.as_deref(),
        Some("canceled" | "closed" | "fraud" | "completed")
    ) {
        return Err(problem(409, "order_locked"));
    }
    let mut items = Vec::new();
    let mut sum = 0i32;
    for line in ctx.body["lines"].as_array().ok_or_else(invalid)? {
        let item = parse_id(line["order_line_id"].as_str().ok_or_else(invalid)?, "line_")?;
        let qty = line["qty"].as_i64().ok_or_else(invalid)? as i32;
        sum = sum.checked_add(qty).ok_or_else(invalid)?;
        let model = order
            .items()
            .filter(crate::models::sales::OrderItem::id.eq(item))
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
    let (name, doc) = match ctx.op {
        Op::CancelLines => {
            if snapshot["payment_state"] != "unpaid" || !order.can_cancel().await? {
                return Err(problem(409, "cancellation_unavailable"));
            }
            crate::events::OrderCanceling { order: order.clone() }
                .dispatch()
                .await?;
            for (line, qty) in items {
                let item = order
                    .items()
                    .filter(crate::models::sales::OrderItem::id.eq(line))
                    .first_or_fail()
                    .await?;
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
