use super::*;
use crate::{
    models::product::Product,
    product::{
        data::product_channel_ids,
        indexers::{FlatIndexer, PriceIndexer},
        jobs::search::IndexProducts,
        repository,
    },
};
use laravel::numeric::Decimal;

pub(super) async fn read(ctx: &Context) -> Result<Reply> {
    let id = if ctx.op == Op::ListProducts {
        None
    } else {
        Some(ctx.id("product_id", "prod_")?)
    };
    let ch = ctx.channel;
    let channel = &ctx.code;
    let sku = ctx.q("sku");
    let ean = ctx.q("ean");
    let after = ctx.position()?.and_then(|v| v.as_i64()).unwrap_or_default();
    let limit = ctx.limit()?;
    let take = limit as i64 + 1;
    let currency = core::current().base_currency_code();
    let rows=db::query!("SELECT p.id,p.parent_id,p.type,p.sku,coalesce(v.revision,1) AS revision,
        a.ean,a.enabled,a.price,a.special,a.starts,a.ends,a.tax,
        (SELECT coalesce(jsonb_agg(jsonb_build_object('group_id',customer_group_id,'regular',regular_min_price::text,'effective',min_price::text) ORDER BY customer_group_id),jsonb_build_array())
         FROM product_price_indices WHERE product_id=p.id AND channel_id={ch}) AS groups
        FROM products p JOIN product_channels c ON c.product_id=coalesce(p.parent_id,p.id) AND c.channel_id={ch}
        LEFT JOIN rr_api_versions v ON v.channel_id={ch} AND v.kind='product' AND v.resource_id=p.id
        LEFT JOIN LATERAL (SELECT max(text_value) FILTER(WHERE code='ean') AS ean,
          bool_or(boolean_value) FILTER(WHERE code='status') AS enabled,
          max(float_value) FILTER(WHERE code='price') AS price,max(float_value) FILTER(WHERE code='special_price') AS special,
          (max(date_value) FILTER(WHERE code='special_price_from'))::text AS starts,(max(date_value) FILTER(WHERE code='special_price_to'))::text AS ends,
          max(integer_value) FILTER(WHERE code='tax_category_id') AS tax
          FROM product_attribute_values x JOIN attributes b ON b.id=x.attribute_id
          WHERE x.product_id=p.id AND (x.channel IS NULL OR x.channel={channel}) AND x.locale IS NULL) a ON true
        WHERE p.id>{after} AND ({id}::bigint IS NULL OR p.id={id}) AND ({sku}::text IS NULL OR p.sku={sku})
        AND ({ean}::text IS NULL OR a.ean={ean}) ORDER BY p.id LIMIT {take}").select().await?;
    let more = rows.len() > limit;
    let mut last = 0;
    let mut items = Vec::new();
    for row in rows.into_iter().take(limit) {
        last = row.try_get::<u32>("id")?;
        let amount = |n: Option<Decimal>| n.as_ref().map(|n| orders::money(Some(n), &currency)).transpose();
        let mut groups = row.try_get::<Value>("groups")?;
        for entry in groups.as_array_mut().ok_or_else(invalid)? {
            for key in ["regular", "effective"] {
                let value = entry[key]
                    .as_str()
                    .ok_or_else(invalid)?
                    .parse::<Decimal>()
                    .map_err(|_| invalid())?;
                entry[key] = orders::money(Some(&value), &currency)?;
            }
        }
        let item = json!({"id":format!("prod_{last}"),"variant_id":format!("var_{last}"),"parent_id":row.try_get::<Option<u32>>("parent_id")?.map(|p|format!("prod_{p}")),
            "sku":row.try_get::<String>("sku")?,"ean":row.try_get::<Option<String>>("ean")?,"type":row.try_get::<String>("type")?,
            "active":row.try_get::<Option<bool>>("enabled")?.unwrap_or_default(),"channel":channel,"revision":row.try_get::<i64>("revision")?,
            "tax_category_id":row.try_get::<Option<i32>>("tax")?,"price":amount(row.try_get("price")?)?,
            "special_price":amount(row.try_get("special")?)?,"special_from":row.try_get::<Option<String>>("starts")?,
            "special_to":row.try_get::<Option<String>>("ends")?,"group_prices":groups});
        if id.is_some() {
            return Ok(ok(item));
        }
        items.push(item);
    }
    if id.is_some() {
        return Err(missing());
    }
    let next = if more { Some(ctx.cursor(json!(last))?) } else { None };
    Ok(ok(json!({"items":items,"next_cursor":next})))
}

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    let id = ctx.id("product_id", "prod_")?;
    let channel = &ctx.code;
    let product = Product::query()
        .filter(Product::id.eq(id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(missing)?;
    let parent = product.parent_id.unwrap_or(id);
    let channels = product_channel_ids(parent).await?;
    if !channels.contains(&ctx.channel) {
        return Err(missing());
    }
    if channels.len() != 1 || !matches!(product.r#type.as_str(), "simple" | "virtual" | "downloadable") {
        return Err(problem(409, "shared_or_composite_price"));
    }
    let ch = ctx.channel;
    db::query!(
        "INSERT INTO rr_api_versions(kind,resource_id,channel_id,revision) VALUES('product',{id},{ch},1)
        ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    let version = db::query!(
        "SELECT revision FROM rr_api_versions WHERE kind='product' AND resource_id={id} AND channel_id={ch} FOR UPDATE"
    )
    .scalar::<i64>()
    .await?;
    if version != ctx.body["expected_revision"].as_i64() {
        return Err(problem(409, "product_revision_changed"));
    }
    let code = core::current().base_currency_code();
    if ctx.string("currency")? != code {
        return Err(problem(409, "base_currency_required"));
    }
    let scale = orders::money(None, &code)?["scale"].as_u64().ok_or_else(invalid)? as u32;
    let from_minor = |n: i64| (Decimal::from(n) / Decimal::from(10_i64.pow(scale))).to_string();
    let mut data = json!({"channel":channel,"price":from_minor(ctx.number("price_minor")?)});
    let mut fields = vec!["price"];
    if let Some(special) = ctx.body.get("special_minor") {
        let start = ctx.body["special_from"].as_str().unwrap_or_default();
        let end = ctx.body["special_to"].as_str().unwrap_or_default();
        if (!end.is_empty() && start > end) || (special.is_null() && (!start.is_empty() || !end.is_empty())) {
            return Err(invalid());
        }
        data["special_price"] = json!(special.as_i64().map(from_minor).unwrap_or_default());
        data["special_price_from"] = json!(start);
        data["special_price_to"] = json!(end);
        fields.extend(["special_price", "special_price_from", "special_price_to"]);
    } else if ctx.body.get("special_from").is_some() || ctx.body.get("special_to").is_some() {
        return Err(invalid());
    }
    let updated = repository::update_with(data, id, &fields, &[]).await?;
    let mut ids = repository::composite_parent_ids(&[id]).await?;
    ids.insert(0, id);
    PriceIndexer.reindex_products(&ids).await?;
    FlatIndexer.refresh(&updated).await?;
    IndexProducts { product_ids: ids }.dispatch().await?;
    read(ctx).await
}
