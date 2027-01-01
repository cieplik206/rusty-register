use super::*;

pub(super) async fn perform(ctx: &Context) -> Result<Reply> {
    let actor = &ctx.actor;
    let ch = ctx.channel;
    let key = hash(&ctx.key);
    let fp = hash(&json!([format!("{:?}", ctx.op), ctx.path, ctx.query, ctx.body, ctx.etag]).to_string());
    let reference = ctx.body["reference"].as_str();
    let first = db::query!(
        "INSERT INTO rr_api_commands(actor,channel_id,key_hash,fingerprint)
 VALUES({actor},{ch},{key},{fp}) ON CONFLICT(actor,channel_id,key_hash) DO NOTHING RETURNING 1"
    )
    .scalar::<i32>()
    .await?;
    if first.is_none() {
        let row=db::query!("SELECT fingerprint,result FROM rr_api_commands WHERE actor={actor} AND channel_id={ch} AND key_hash={key} FOR UPDATE").select_one().await?.ok_or_else(missing)?;
        if row.try_get::<String>("fingerprint")? != fp {
            return Err(problem(409, "key_reused"));
        }
        let data: Value = row.try_get("result")?;
        return Ok(serde_json::from_value(data)?);
    }
    let mut replay = None;
    if let Some(reference) = reference {
        let lock = hash(&json!([actor, ch, reference]).to_string());
        db::query!("SELECT pg_advisory_xact_lock(hashtextextended({lock},0))")
            .statement()
            .await?;
        if let Some(row)=db::query!("SELECT fingerprint,result FROM rr_api_documents WHERE actor={actor} AND channel_id={ch} AND reference={reference}").select_one().await?{
 if row.try_get::<String>("fingerprint")?!=fp{return Err(problem(409,"reference_reused"))}
 replay=Some(serde_json::from_value::<Reply>(row.try_get("result")?)?);
 }
    }
    let reply = if let Some(receipt) = replay {
        receipt
    } else {
        let reference_text = reference.unwrap_or("");
        db::query!(
            "SELECT set_config('rr.api_actor',{actor},true), set_config('rr.api_reference',{reference_text},true)"
        )
        .statement()
        .await?;
        let reply = Box::pin(dispatch(ctx)).await?;
        if let Some(reference) = reference {
            let result = serde_json::to_value(&reply)?;
            let reason = ctx.body["reason"].as_str();
            let counted_at = ctx.body["counted_at"]
                .as_str()
                .map(|s| s.parse::<laravel::time::Timestamp>())
                .transpose()?;
            let (kind, id) = match ctx.op {
                Op::ReturnDecision => ("return_decisions", ctx.id("order_id", "ord_")?),
                Op::Restock => ("restocks", ctx.id("order_id", "ord_")?),
                Op::Price => ("prices", ctx.id("product_id", "prod_")?),
                Op::CreateProduct => (
                    "products",
                    parse_id(reply.data["id"].as_str().unwrap_or_default(), "prod_")?,
                ),
                Op::CreateVariants => ("variants", ctx.id("product_id", "prod_")?),
                Op::UpdateProduct => ("contents", ctx.id("product_id", "prod_")?),
                Op::SetCategories => ("categories", ctx.id("product_id", "prod_")?),
                Op::AddImage | Op::ArrangeImages => ("images", ctx.id("product_id", "prod_")?),
                Op::SetVisibility => ("visibility", ctx.id("product_id", "prod_")?),
                Op::CreateOption => ("options", ctx.id("attribute_id", "attr_")?),
                Op::InvoiceLines => ("invoices", ctx.id("order_id", "ord_")?),
                Op::PrepareShipment => ("preparations", ctx.id("order_id", "ord_")?),
                Op::Advance => ("fulfillment", ctx.id("order_id", "ord_")?),
                Op::ShipLines => ("shipments", ctx.id("order_id", "ord_")?),
                Op::CancelLines => ("cancellations", ctx.id("order_id", "ord_")?),
                Op::CountSourceItem => ("counts", ctx.id("item_id", "itm_")?),
                _ => ("movements", ctx.id("item_id", "itm_")?),
            };
            db::query!(
                "INSERT INTO rr_api_documents(actor,channel_id,reference,kind,resource_id,fingerprint,result,reason,counted_at)
 VALUES({actor},{ch},{reference},{kind},{id},{fp},{result},{reason},{counted_at})"
            )
            .statement()
            .await?;
        }
        reply
    };
    let result = serde_json::to_value(&reply)?;
    db::query!("UPDATE rr_api_commands SET result={result} WHERE actor={actor} AND channel_id={ch} AND key_hash={key}")
        .statement()
        .await?;
    Ok(reply)
}

pub(super) async fn document(ctx: &Context, kind: &str, id: u32, doc: &str) -> Result<Reply> {
    let ch = ctx.channel;
    let result = db::query!(
        "SELECT result FROM rr_api_documents WHERE channel_id={ch} AND kind={kind} AND resource_id={id}
 AND result->'data'->>'id'={doc}"
    )
    .scalar::<Value>()
    .await?
    .ok_or_else(missing)?;
    Ok(ok(result["data"].clone()))
}

pub(super) async fn lookup(ctx: &Context) -> Result<Reply> {
    let actor = &ctx.actor;
    let ch = ctx.channel;
    let reference = ctx
        .q("reference")
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(invalid)?;
    let row=db::query!("SELECT kind,result,created_at FROM rr_api_documents WHERE actor={actor} AND channel_id={ch} AND reference={reference}").select_one().await?.ok_or_else(missing)?;
    let kind = row.try_get::<String>("kind")?;
    let scope = match kind.as_str() {
        "counts" | "movements" => "inventory:read",
        "prices" | "products" | "variants" | "contents" | "categories" | "images" | "visibility" | "options" => {
            "products:read"
        }
        _ => "orders:read",
    };
    if !ctx.can(scope) {
        return Err(problem(403, "forbidden"));
    }
    let result = row.try_get::<Value>("result")?;
    Ok(ok(
        json!({"kind":kind,"reference":reference,"committed_at":row.try_get::<laravel::time::Timestamp>("created_at")?.to_string(),
        "result":result["data"],"location":result["location"]}),
    ))
}
