use super::*;
use crate::{
    models::product::Product,
    product::{
        data::{is_empty, product_channel_ids},
        indexers::InventoryIndexer,
        types,
    },
};

pub(super) async fn read(ctx: &Context) -> Result<Reply> {
    match ctx.op {
        Op::Reservations => reservations(ctx).await,
        Op::ShowAvailability => Ok(ok(availability(ctx, ctx.id("variant_id", "var_")?).await?)),
        Op::ShowMovement => {
            let id = ctx.id("item_id", "itm_")?;
            source(ctx, Some(id)).await?;
            commands::document(ctx, "movements", id, ctx.param("movement_id")?).await
        }
        Op::ListInventory => source(ctx, None).await,
        _ => source(ctx, Some(ctx.id("item_id", "itm_")?)).await,
    }
}

fn etag(item: &Value) -> String {
    format!("\"{}-v{}\"", item["id"].as_str().unwrap_or_default(), item["revision"])
}

async fn source(ctx: &Context, id: Option<u32>) -> Result<Reply> {
    let ch = ctx.channel;
    let sku = ctx.q("sku");
    let variant = ctx.q("variant_id").map(|v| parse_id(v, "var_")).transpose()?;
    let source = ctx.q("source_id").map(|v| parse_id(v, "src_")).transpose()?;
    let vendor = ctx.q("vendor_id").map(|v| parse_id(v, "vendor_")).transpose()?;
    let after = ctx.position()?.and_then(|v| v.as_i64()).unwrap_or_default();
    let limit = ctx.limit()?;
    let take = limit as i64 + 1;
    let rows=db::query!("SELECT i.id, i.product_id, i.inventory_source_id, i.vendor_id, i.qty,p.sku,s.status AS active,
 NOT EXISTS(SELECT 1 FROM channel_inventory_sources other WHERE other.inventory_source_id=i.inventory_source_id AND other.channel_id<>{ch}) AS isolated,
 coalesce(a.revision,1) AS availability_revision, coalesce(r.qty,0) AS reserved,
 coalesce(v.revision,1) AS revision,coalesce(v.changed_at,p.updated_at,p.created_at,'epoch'::timestamptz) AS updated_at
 FROM product_inventories i JOIN products p ON p.id=i.product_id
 JOIN channel_inventory_sources c ON c.inventory_source_id=i.inventory_source_id AND c.channel_id={ch}
 JOIN inventory_sources s ON s.id=i.inventory_source_id
 LEFT JOIN product_ordered_inventories r ON r.product_id=i.product_id AND r.channel_id={ch}
 LEFT JOIN rr_api_versions a ON a.channel_id={ch} AND a.kind='availability' AND a.resource_id=i.product_id
 LEFT JOIN rr_api_versions v ON v.channel_id=c.channel_id AND v.kind='source_item' AND v.resource_id=i.id
 WHERE ({sku}::text IS NULL OR p.sku={sku}) AND i.id>{after} AND i.id=coalesce({id}::bigint,i.id) AND i.product_id=coalesce({variant}::bigint,i.product_id)
 AND i.inventory_source_id=coalesce({source}::bigint,i.inventory_source_id) AND i.vendor_id=coalesce({vendor}::integer,i.vendor_id)
 ORDER BY i.id LIMIT {take}").select().await?;
    let more = rows.len() > limit;
    let mut items = Vec::new();
    let mut last = 0;
    for row in rows.into_iter().take(limit) {
        last = row.try_get::<u32>("id")?;
        let mut item = json!({"id":format!("itm_{last}"),"source_id":format!("src_{}",row.try_get::<u32>("inventory_source_id")?),
 "vendor_id":format!("vendor_{}",row.try_get::<i32>("vendor_id")?),"variant_id":format!("var_{}",row.try_get::<u32>("product_id")?),
 "sku":row.try_get::<String>("sku")?,"on_hand":row.try_get::<i32>("qty")?,"revision":row.try_get::<i64>("revision")?,
 "updated_at":row.try_get::<laravel::time::Timestamp>("updated_at")?.to_string()});
        if ctx.direct() {
            item["availability_revision"] = json!(row.try_get::<i64>("availability_revision")?);
            item["pool_reserved"] = json!(row.try_get::<i32>("reserved")?);
            item["active"] = json!(row.try_get::<bool>("active")?);
            item["isolated"] = json!(row.try_get::<bool>("isolated")?);
        }
        if id.is_some() {
            return Ok(Reply {
                etag: Some(etag(&item)),
                ..ok(item)
            });
        }
        items.push(item);
    }
    if id.is_some() {
        return Err(missing());
    }
    let next = if more { Some(ctx.cursor(json!(last))?) } else { None };
    Ok(ok(json!({"items":items,"next_cursor":next})))
}

pub(super) async fn availability(ctx: &Context, pid: u32) -> Result<Value> {
    let ch = ctx.channel;
    let product = Product::find(pid).await?.ok_or_else(missing)?;
    if !product_channel_ids(product.parent_id.unwrap_or(pid))
        .await?
        .contains(&ch)
    {
        return Err(missing());
    }
    let managed =
        types::is_inventory_manageable(&product.r#type) && !is_empty(&product.attribute_value("manage_stock").await?);
    let row=db::query!("SELECT
 (SELECT coalesce(sum(i.qty),0)::bigint FROM product_inventories i JOIN channel_inventory_sources c USING(inventory_source_id)
 JOIN inventory_sources s ON s.id=c.inventory_source_id WHERE s.status AND c.channel_id={ch} AND i.product_id={pid}) AS physical,
 EXISTS (SELECT 1 FROM product_sale_holds WHERE product_id={pid}) AS held,
 coalesce((SELECT qty FROM product_ordered_inventories WHERE product_id={pid} AND channel_id={ch}),0)::bigint AS reserved,
 coalesce((SELECT revision FROM rr_api_versions WHERE kind='availability' AND channel_id={ch} AND resource_id={pid}),1)::bigint AS revision").select_one().await?.ok_or_else(missing)?;
    let physical: i64 = row.try_get("physical")?;
    let reserved: i64 = row.try_get("reserved")?;
    let held: bool = row.try_get("held")?;
    let salable = if held {
        Some(0)
    } else {
        managed.then_some((physical - reserved).max(0))
    };
    let backorders = !held && core::current().config_flag("catalog.inventory.stock_options.back_orders");
    Ok(
        json!({"variant_id":format!("var_{pid}"),"channel":ctx.code,"pool_id":format!("pool_{ch}"),"revision":row.try_get::<i64>("revision")?,
 "managed":managed,"backorders":backorders,"on_hand":managed.then_some(physical),"reserved":reserved,"safety_stock":0,
 "salable":salable,"shortage":if managed{(reserved-physical).max(0)}else{0},"as_of":timestamp(now())?}),
    )
}

pub(super) async fn isolated_source(ch: u32, source: u32) -> Result<()> {
    let available = db::query!(
        "SELECT EXISTS(SELECT 1 FROM inventory_sources i JOIN channel_inventory_sources c ON i.id=c.inventory_source_id
 WHERE i.status AND i.id={source} AND c.channel_id={ch})"
    )
    .scalar::<bool>()
    .await?;
    if available != Some(true) {
        return Err(missing());
    }
    if db::query!("SELECT EXISTS(SELECT 1 FROM channel_inventory_sources c WHERE c.inventory_source_id={source} AND c.channel_id<>{ch})").scalar::<bool>().await?==Some(true){
 return Err(problem(409,"shared_source"))
 }
    Ok(())
}

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    let id = ctx.id("item_id", "itm_")?;
    let ch = ctx.channel;
    let locked = db::query!(
        "SELECT i.product_id FROM product_inventories i
 JOIN channel_inventory_sources c ON c.inventory_source_id=i.inventory_source_id
 WHERE i.id={id} AND c.channel_id={ch}"
    )
    .scalar::<u32>()
    .await?
    .ok_or_else(missing)?;
    crate::sales::lock_stock(vec![locked]).await?;
    let row = db::query!(
        "SELECT i.product_id,i.inventory_source_id,i.qty FROM product_inventories i
 JOIN channel_inventory_sources c ON c.inventory_source_id=i.inventory_source_id
 WHERE i.id={id} AND c.channel_id={ch} AND i.product_id={locked} FOR UPDATE OF i"
    )
    .select_one()
    .await?
    .ok_or_else(missing)?;
    let pid: u32 = row.try_get("product_id")?;
    isolated_source(ch, row.try_get("inventory_source_id")?).await?;
    let current = source(ctx, Some(id)).await?;
    let before = i64::from(row.try_get::<i32>("qty")?);
    let count = ctx.op == Op::CountSourceItem;
    if count && current.etag != ctx.etag {
        return Err(Problem {
            status: 412,
            code: "stock_version_mismatch",
            extra: json!({"current_revision":current.data["revision"]}),
        }
        .into());
    }
    let after = if count {
        ctx.number("on_hand")?
    } else {
        before + ctx.number("delta")?
    };
    let qty = i32::try_from(after)
        .ok()
        .filter(|n| *n >= 0)
        .ok_or_else(|| problem(409, "invalid_quantity"))?;
    let state = availability(ctx, pid).await?;
    if !state["managed"].as_bool().unwrap_or_default() {
        return Err(problem(409, "unmanaged"));
    }
    if count
        && ctx
            .body
            .get("availability_revision")
            .is_some_and(|r| r != &state["revision"])
    {
        return Err(Problem {
            status: 412,
            code: "availability_revision_changed",
            extra: json!({"current_revision":state["revision"]}),
        }
        .into());
    }
    let shortage =
        state["on_hand"].as_i64().unwrap_or_default() + after - before < state["reserved"].as_i64().unwrap_or_default();
    if shortage
        && count
        && (ctx.body["acknowledge_shortage"] != true || ctx.body["availability_revision"] != state["revision"])
    {
        return Err(Problem {
            status: 409,
            code: "shortage_confirmation_required",
            extra: json!({"current_revision":state["revision"]}),
        }
        .into());
    }
    db::query!("UPDATE product_inventories SET qty={qty} WHERE id={id}")
        .statement()
        .await?;
    InventoryIndexer
        .reindex_rows(&[Product::find_or_fail(pid).await?])
        .await?;
    let result = source(ctx, Some(id)).await?;
    if count {
        return Ok(result);
    }
    let movement = format!("mov_{}", random_id()?);
    Ok(created(
        json!({"id":movement,"item_id":format!("itm_{id}"),"reference":ctx.body["reference"],"before":before,
 "after":after,"revision":result.data["revision"],"occurred_at":timestamp(now())?}),
        format!("/api/v1/admin/inventory/items/itm_{id}/movements/{movement}"),
    ))
}

async fn reservations(ctx: &Context) -> Result<Reply> {
    let pid = ctx.id("variant_id", "var_")?;
    let ch = ctx.channel;
    let state = availability(ctx, pid).await?;
    let rows=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('order_id','ord_'||o.id,'origin',o.origin,
        'order_line_id','line_'||coalesce(i.parent_id,i.id),'stock_line_id','line_'||i.id,
        'variant_id','var_'||i.product_id,'qty_reserved',i.qty_reserved,'state','active') ORDER BY i.id),jsonb_build_array()) AS items,
        coalesce(sum(i.qty_reserved),0)::bigint AS tracked,
        coalesce((SELECT revision FROM rr_api_versions WHERE kind='availability' AND channel_id={ch} AND resource_id={pid}),1) AS revision
        FROM order_items i JOIN orders o ON i.order_id=o.id WHERE o.channel_id={ch} AND i.product_id={pid} AND i.qty_reserved>0")
        .select_one().await?.ok_or_else(missing)?;
    if state["revision"] != rows.try_get::<i64>("revision")? {
        return Err(problem(409, "availability_revision_changed"));
    }
    let tracked = rows.try_get::<i64>("tracked")?;
    Ok(ok(
        json!({"availability":state,"items":rows.try_get::<Value>("items")?,"tracked":tracked,"reconciled":state["reserved"]==tracked}),
    ))
}
