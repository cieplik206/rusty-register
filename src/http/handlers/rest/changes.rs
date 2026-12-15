use super::*;

pub(super) async fn handle(ctx: &Context) -> Result<Reply> {
    let ch = ctx.channel;
    let orders = ctx.can("orders:read");
    let stock = ctx.can("inventory:read");
    let catalog = ctx.can("products:read");
    if !orders && !stock && !catalog {
        return Err(problem(403, "forbidden"));
    }
    let limit = ctx.limit()? as i64;
    // Assign positions only to visible, committed rows. Concurrent writers may take IDs in the
    // opposite order to commits. Serialise publication per channel without blocking checkout.
    db::query!("SELECT pg_advisory_xact_lock(751030,{ch}::integer)")
        .statement()
        .await?;
    let last = db::query!("SELECT COALESCE(max(position),0) FROM rr_api_changes WHERE channel_id={ch}")
        .scalar::<i64>()
        .await?
        .unwrap_or_default();
    let count=db::query!("WITH batch AS (SELECT id,row_number() OVER (ORDER BY id) AS nr FROM rr_api_changes WHERE channel_id={ch} AND position IS NULL)
 UPDATE rr_api_changes a SET position={last}+batch.nr FROM batch WHERE a.id=batch.id").update().await?;
    let high = last + count as i64;
    if ctx.op == Op::StartFeed {
        let cursor = ctx.cursor(json!(high))?;
        return Ok(ok(json!({"cursor":cursor,"expires_at":timestamp(now()+86400*30)?})));
    }
    let pos = ctx.position()?.and_then(|v| v.as_i64()).ok_or_else(invalid)?;
    let take = limit + 1;
    let rows=db::query!("SELECT id,kind,resource_id,revision,event_type,deleted,position,occurred_at,
 (SELECT origin FROM orders WHERE id=resource_id AND channel_id={ch} AND kind='order') AS origin FROM rr_api_changes
 WHERE channel_id={ch} AND position>{pos} AND position<={high} AND ((kind='product' AND {catalog}) OR (kind='order' AND {orders}) OR (kind IN ('source_item','availability') AND {stock}))
 ORDER BY position LIMIT {take}").select().await?;
    let more = rows.len() > limit as usize;
    let mut next = high;
    let mut items = Vec::new();
    for row in rows.into_iter().take(limit as usize) {
        if more {
            next = row.try_get("position")?;
        }
        let mut item = event(&row, &ctx.code)?;
        if ctx.direct() && item["resource_type"] == "order" {
            item["origin"] = json!(row.try_get::<Option<String>>("origin")?);
        }
        items.push(item);
    }
    Ok(ok(
        json!({"items":items,"next_cursor":ctx.cursor(json!(next))?,"has_more":more}),
    ))
}

pub(super) fn event(row: &db::Row, channel: &str) -> Result<Value> {
    let kind: String = row.try_get("kind")?;
    let prefix = match kind.as_str() {
        "order" => "ord",
        "product" => "prod",
        "availability" => "var",
        _ => "itm",
    };
    let id: i64 = row.try_get("resource_id")?;
    Ok(
        json!({"event_id":format!("evt_{}",row.try_get::<i64>("id")?),"event_type":row.try_get::<String>("event_type")?,
 "schema_version":1,"channel":channel,"resource_id":format!("{prefix}_{id}"),"resource_type":kind,
 "resource_revision":row.try_get::<i64>("revision")?,"deleted":row.try_get::<bool>("deleted")?,
 "occurred_at":row.try_get::<laravel::time::Timestamp>("occurred_at")?.to_string()}),
    )
}
