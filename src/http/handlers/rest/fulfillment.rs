use super::*;
use crate::{
    models::sales::Order,
    sales::{outbox, reservations},
};

pub(super) async fn packages(ctx: &Context, id: u32, revision: i64, document: Option<&str>) -> Result<Value> {
    let shipment = document.map(|s| parse_id(s, "ship_")).transpose()?;
    let reference = ctx.q("reference");
    let rows=db::query!("SELECT jsonb_build_object('id','ship_'||s.id,'order_id','ord_'||s.order_id,
         'carrier',s.carrier_title,'service',s.service,'tracking_number',s.track_number,'tracking_url',s.tracking_url,
         'source_id','src_'||s.inventory_source_id,'reference',s.external_reference,'issued_at',s.created_at AT TIME ZONE 'UTC',
         'dispatched_at',s.dispatched_at,'delivered_at',s.delivered_at,
         'lines',coalesce((SELECT jsonb_agg(jsonb_build_object('order_line_id','line_'||i.order_item_id,'sku',i.sku,'qty',i.qty) ORDER BY i.id)
           FROM shipment_items i WHERE i.shipment_id=s.id),jsonb_build_array())) AS package
         FROM shipments s WHERE s.order_id={id} AND ({shipment}::bigint IS NULL OR s.id={shipment})
         AND ({reference}::text IS NULL OR s.external_reference={reference}) ORDER BY s.id").select().await?;
    let mut items = Vec::new();
    for row in rows {
        let mut item = row.try_get::<Value>("package")?;
        item["order_revision"] = json!(revision);
        if shipment.is_some() {
            return Ok(item);
        }
        items.push(item);
    }
    if shipment.is_some() {
        return Err(missing());
    }
    Ok(json!({"order_id":format!("ord_{id}"),"order_revision":revision,"items":items}))
}

pub(super) async fn details(id: u32, v: &mut Value) -> Result<()> {
    let row=db::query!("SELECT stage,
        (SELECT coalesce(jsonb_agg(jsonb_build_object('stage',stage,'at',occurred_at,'reference',reference,'shipment_id','ship_'||shipment_id) ORDER BY id),jsonb_build_array())
         FROM rr_fulfillment_steps WHERE order_id={id}) AS history,
        (SELECT coalesce(jsonb_agg(jsonb_build_object('id','prep_'||id,'reference',reference,'carrier',carrier,'service',service,
          'tracking_number',tracking_number,'tracking_url',tracking_url,'shipment_id','ship_'||shipment_id,'created_at',created_at) ORDER BY id),jsonb_build_array())
         FROM rr_preparations WHERE order_id={id}) AS preparations FROM rr_fulfillment WHERE order_id={id}").select_one().await?.ok_or_else(missing)?;
    v["operational_state"] = json!(row.try_get::<Option<String>>("stage")?);
    v["fulfillment_history"] = row.try_get("history")?;
    v["preparations"] = row.try_get("preparations")?;
    Ok(())
}

/// A purchase whose stock its owner has not confirmed may not be picked, packed or sent.
pub(super) async fn ensure_reserved(id: u32) -> Result<()> {
    match reservations::blocks_fulfillment(id).await? {
        Some(code) => Err(problem(409, code)),
        None => Ok(()),
    }
}

pub(super) async fn prepare(ctx: &Context, order: &Order) -> Result<Reply> {
    let id = order.id;
    let reference = ctx.string("reference")?;
    let carrier = ctx.string("carrier")?;
    let tracking = ctx.string("tracking_number")?;
    let link = ctx.body["tracking_url"].as_str();
    let service = ctx.body["service"].as_str();
    if !order.can_ship().await? {
        return Err(problem(409, "shipment_unavailable"));
    }
    let prep = db::query!(
        "INSERT INTO rr_preparations(order_id,reference,carrier,tracking_number,tracking_url,service)
     VALUES({id},{reference},{carrier},{tracking},{link},{service}) ON CONFLICT DO NOTHING RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .ok_or_else(|| problem(409, "package_exists"))?;
    receipt(ctx, id, format!("prep_{prep}")).await
}

pub(super) async fn check_package(ctx: &Context, id: u32) -> Result<Option<i64>> {
    let reference = ctx.string("reference")?;
    let carrier = ctx.string("carrier")?;
    let tracking = ctx.body["tracking_number"].as_str();
    if db::query!(
        "SELECT EXISTS(SELECT 1 FROM shipments WHERE order_id={id} AND
      (external_reference={reference} OR (carrier_title={carrier} AND track_number={tracking})))"
    )
    .scalar::<bool>()
    .await?
        == Some(true)
    {
        return Err(problem(409, "package_exists"));
    }
    let prior = ctx.body["preparation_reference"].as_str();
    let row = db::query!(
        "SELECT id,reference,carrier,tracking_number,shipment_id FROM rr_preparations WHERE order_id={id}
      AND (reference={prior} OR (carrier={carrier} AND tracking_number={tracking})) FOR UPDATE"
    )
    .select_one()
    .await?;
    match row {
        Some(r)
            if r.try_get::<Option<u32>>("shipment_id")?.is_none()
                && Some(r.try_get::<String>("reference")?.as_str()) == prior
                && r.try_get::<String>("carrier")? == carrier
                && Some(r.try_get::<String>("tracking_number")?.as_str()) == tracking =>
        {
            Ok(Some(r.try_get("id")?))
        }
        None if prior.is_none() => Ok(None),
        _ => Err(problem(409, "preparation_mismatch")),
    }
}

pub(super) async fn issued(ctx: &Context, shipment: u32, prep: Option<i64>) -> Result<()> {
    let reference = ctx.string("reference")?;
    let service = ctx.body["service"].as_str();
    let link = ctx.body["tracking_url"].as_str();
    db::query!(
        "UPDATE shipments SET external_reference={reference},
        service=coalesce({service},(SELECT service FROM rr_preparations WHERE id={prep})),
        tracking_url=coalesce({link},(SELECT tracking_url FROM rr_preparations WHERE id={prep})) WHERE id={shipment}"
    )
    .statement()
    .await?;
    db::query!("UPDATE rr_preparations SET shipment_id={shipment} WHERE id={prep}")
        .statement()
        .await?;
    Ok(())
}

async fn receipt(ctx: &Context, id: u32, key: String) -> Result<Reply> {
    Ok(created(
        json!({"id":key,"order_id":format!("ord_{id}"),"order_revision":orders::revision(ctx.channel,id).await?,
        "reference":ctx.body["reference"]}),
        format!("/api/v1/admin/orders/ord_{id}?expand=direct"),
    ))
}

pub(super) async fn advance(ctx: &Context, order: &Order, snapshot: &Value) -> Result<Reply> {
    let id = order.id;
    let stage = ctx.string("stage")?;
    let reference = ctx.string("reference")?;
    let package = ctx.body["shipment_id"]
        .as_str()
        .map(|s| parse_id(s, "ship_"))
        .transpose()?;
    let at = ctx.body["occurred_at"]
        .as_str()
        .map(|s| s.parse::<laravel::time::Timestamp>())
        .transpose()?
        .unwrap_or_else(|| laravel::now().timestamp());
    if at > laravel::now().timestamp() {
        return Err(invalid());
    }
    if !matches!(stage, "waiting_for_stock" | "on_hold" | "delivered") {
        ensure_reserved(id).await?;
    }
    if matches!(stage, "dispatched" | "delivered") {
        let sid = package.ok_or_else(invalid)?;
        let changed = if stage == "dispatched" {
            db::query!("UPDATE shipments SET dispatched_at={at} WHERE id={sid} AND order_id={id}
               AND dispatched_at IS NULL AND (created_at IS NULL OR created_at<={at}) AND coalesce(track_number,'')<>''").update().await?
        } else {
            db::query!(
                "UPDATE shipments SET delivered_at={at} WHERE id={sid} AND order_id={id}
               AND dispatched_at<={at} AND delivered_at IS NULL"
            )
            .update()
            .await?
        };
        if changed != 1 {
            return Err(problem(409, "invalid_transition"));
        }
        if stage == "dispatched" {
            outbox::first_handover(id, sid, at).await?;
        }
    } else {
        if package.is_some() || !order.can_ship().await? {
            return Err(problem(409, "invalid_transition"));
        }
        let current=db::query!("SELECT stage FROM rr_fulfillment_steps WHERE order_id={id} AND shipment_id IS NULL ORDER BY id DESC LIMIT 1").scalar::<String>().await?;
        let valid = match stage {
            "accepted" => matches!(current.as_deref(), None | Some("on_hold" | "waiting_for_stock")),
            "waiting_for_stock" | "on_hold" => current.as_deref() != Some(stage),
            "picking" => current.as_deref() == Some("accepted"),
            "packed" => current.as_deref() == Some("picking"),
            "ready" => current.as_deref() == Some("packed"),
            _ => false,
        };
        if !valid {
            return Err(problem(409, "invalid_transition"));
        }
        if matches!(stage, "picking" | "packed" | "ready")
            && snapshot["payment_state"] != "paid"
            && !order
                .payment()
                .first()
                .await?
                .is_some_and(|p| p.method == "cashondelivery")
        {
            return Err(problem(409, "payment_required"));
        }
        if matches!(stage, "picking" | "packed" | "ready") && orders::overpaid(id).await? {
            return Err(problem(409, "overpayment_unsettled"));
        }
    }
    let step = db::query!(
        "INSERT INTO rr_fulfillment_steps(order_id,stage,reference,shipment_id,occurred_at)
        VALUES({id},{stage},{reference},{package},{at}) ON CONFLICT DO NOTHING RETURNING id"
    )
    .scalar::<i64>()
    .await?
    .ok_or_else(|| problem(409, "reference_reused"))?;
    receipt(ctx, id, format!("step_{step}")).await
}
