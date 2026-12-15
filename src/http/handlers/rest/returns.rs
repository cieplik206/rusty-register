use super::*;
use crate::{models::product::Product, product::indexers::InventoryIndexer};

pub(super) async fn read(id: u32, revision: i64) -> Result<Value> {
    let items=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id','rma_'||r.id,'created_at',r.created_at AT TIME ZONE 'UTC',
      'status_id',r.rma_status_id,'status',s.title,'lines',coalesce((
        SELECT jsonb_agg(jsonb_build_object('id','returnline_'||i.id,'order_line_id','line_'||i.order_item_id,
          'variant_id','var_'||i.variant_id,'qty',i.quantity,'reason_id',i.rma_reason_id,'reason',b.title,'resolution',i.resolution) ORDER BY i.id)
        FROM rma_items i LEFT JOIN rma_reasons b ON i.rma_reason_id=b.id WHERE i.rma_id=r.id),jsonb_build_array()),
      'history',coalesce((SELECT jsonb_agg(jsonb_build_object('id','returnevent_'||e.id,'kind',e.kind,'reference',e.reference,
        'decision',e.decision,'status_id',e.status_id,'return_line_id','returnline_'||e.rma_item_id,
        'item_id','itm_'||e.item_id,'qty',e.qty,'created_at',e.created_at) ORDER BY e.id)
        FROM rr_return_events e WHERE e.rma_id=r.id AND e.order_id={id}),jsonb_build_array())) ORDER BY r.id),jsonb_build_array())
        FROM rma r LEFT JOIN rma_statuses s ON s.id=r.rma_status_id WHERE r.order_id={id}").scalar::<Value>().await?;
    Ok(json!({"order_id":format!("ord_{id}"),"order_revision":revision,"items":items}))
}

pub(super) async fn write(ctx: &Context, id: u32) -> Result<Reply> {
    let rma = parse_id(ctx.string("return_id")?, "rma_")?;
    let reference = ctx.string("reference")?;
    db::query!("SELECT id FROM rma WHERE id={rma} AND order_id={id} FOR UPDATE")
        .scalar::<u32>()
        .await?
        .ok_or_else(missing)?;
    let event=if ctx.op==Op::ReturnDecision{
        let decision=ctx.string("decision")?;
        db::query!("INSERT INTO rr_return_events(order_id,rma_id,kind,reference,decision)
          VALUES({id},{rma},'decision',{reference},{decision}) ON CONFLICT DO NOTHING RETURNING id").scalar::<i64>().await?
    }else{
        let rid=parse_id(ctx.string("return_line_id")?,"returnline_")?;
        let item=parse_id(ctx.string("item_id")?,"itm_")?;
        let qty=ctx.number("qty")? as i32;
        let row=db::query!("SELECT i.id,i.product_id,p.inventory_source_id,
            r.quantity-coalesce((SELECT sum(qty) FROM rr_return_events WHERE rma_item_id=r.id),0) AS remaining,
            coalesce(i.qty_shipped,0)-coalesce(i.qty_refunded,0)-coalesce((SELECT sum(qty) FROM rr_return_events WHERE line_id=i.id),0) AS issued,
            (SELECT coalesce(sum(si.qty),0) FROM shipment_items si JOIN shipments s ON si.shipment_id=s.id
             WHERE si.order_item_id=i.id AND s.order_id={id} AND s.inventory_source_id=p.inventory_source_id)
             -coalesce((SELECT sum(qty) FROM rr_return_events WHERE line_id=i.id AND item_id=p.id),0) AS from_source
           FROM rma_items r JOIN order_items i ON r.order_item_id=i.id
           JOIN product_inventories p ON p.product_id=i.product_id AND p.id={item} AND p.vendor_id=0
           WHERE r.rma_id={rma} AND r.id={rid} AND i.order_id={id} AND i.type='simple' AND i.parent_id IS NULL
           FOR UPDATE OF p,i,r").select_one().await?.ok_or_else(missing)?;
        let line=row.try_get::<u32>("id")?;
        let pid=row.try_get::<u32>("product_id")?;
        inventory::isolated_source(ctx.channel,row.try_get("inventory_source_id")?).await?;
        for key in ["remaining","issued","from_source"]{
            if row.try_get::<i64>(key)?<i64::from(qty){return Err(problem(409,"invalid_quantity"))}
        }
        let stock=inventory::availability(ctx,pid).await?;
        if stock["managed"]!=true || stock["revision"]!=ctx.body["availability_revision"]{return Err(problem(409,"availability_revision_changed"))}
        let revision=ctx.number("item_revision")?;
        let ch=ctx.channel;
        if db::query!("UPDATE product_inventories SET qty=qty+{qty} WHERE id={item}
          AND qty<=2147483647-{qty} AND coalesce((SELECT revision FROM rr_api_versions WHERE kind='source_item' AND resource_id={item} AND channel_id={ch}),1)={revision}").update().await?!=1{
            return Err(problem(409,"stock_version_mismatch"))
        }
        InventoryIndexer.reindex_rows(&[Product::find_or_fail(pid).await?]).await?;
        db::query!("INSERT INTO rr_return_events(order_id,rma_id,kind,reference,line_id,rma_item_id,item_id,qty)
          VALUES({id},{rma},'restock',{reference},{line},{rid},{item},{qty}) ON CONFLICT DO NOTHING RETURNING id").scalar::<i64>().await?
    }.ok_or_else(||problem(409,"reference_reused"))?;
    Ok(created(
        json!({"id":format!("returnevent_{event}"),"order_id":format!("ord_{id}"),"order_revision":orders::revision(ctx.channel,id).await?,
      "reference":reference}),
        format!("/api/v1/admin/orders/ord_{id}/returns"),
    ))
}
