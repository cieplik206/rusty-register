use super::{values::refused, *};
use crate::{
    models::product::Product,
    product::{configurable::super_attributes_of, repository},
    support::core::config::is_truthy,
};
use laravel::numeric::Decimal;
use std::collections::{BTreeSet, HashMap};

pub(super) async fn read(ctx: &Context) -> Result<Reply> {
    if ctx.op != Op::ListProducts {
        return Ok(ok(show(ctx, ctx.id("product_id", "prod_")?).await?));
    }
    let after = ctx.position()?.and_then(|v| v.as_i64()).unwrap_or_default();
    let limit = ctx.limit()?;
    let mut items = select(ctx, None, None, after, limit as i64 + 1).await?;
    let more = items.len() > limit;
    items.truncate(limit);
    let next = match items.last() {
        Some((id, _)) if more => Some(ctx.cursor(json!(id))?),
        _ => None,
    };
    let items: Vec<Value> = items.into_iter().map(|(_, item)| item).collect();
    Ok(ok(json!({"items":items,"next_cursor":next})))
}

/// One product. `expand=direct` adds everything a client compares before it writes.
async fn show(ctx: &Context, id: u32) -> Result<Value> {
    let (_, mut item) = select(ctx, Some(id), None, 0, 1).await?.pop().ok_or_else(missing)?;
    if !ctx.direct() {
        return Ok(item);
    }
    let product = Product::find(id).await?.ok_or_else(missing)?;
    let card = match product.parent_id {
        Some(parent) => Product::find(parent).await?.ok_or_else(missing)?,
        None => product.clone(),
    };
    let axes = super_attributes_of(&card).await?;
    let mut variants = if product.r#type == "configurable" {
        select(ctx, None, Some(id), 0, i64::from(i32::MAX)).await?
    } else {
        Vec::new()
    };
    let mut ids: Vec<u32> = variants.iter().map(|(id, _)| *id).collect();
    ids.push(id);
    let mut options: HashMap<u32, Value> = HashMap::new();
    for row in db::query!(
        "SELECT v.product_id,a.code,v.integer_value FROM product_attribute_values v JOIN attributes a ON a.id=v.attribute_id
        WHERE v.product_id IN ({...ids}) AND v.integer_value IS NOT NULL
        AND a.id IN (SELECT attribute_id FROM product_super_attributes WHERE product_id={card.id})"
    )
    .select()
    .await?
    {
        options
            .entry(row.try_get("product_id")?)
            .or_insert_with(|| json!({}))[row.try_get::<String>("code")?] =
            json!(format!("opt_{}", row.try_get::<i32>("integer_value")?));
    }
    for (id, variant) in &mut variants {
        variant["options"] = options.remove(id).unwrap_or_else(|| json!({}));
    }
    let (attributes, translations) = values::show(ctx, &product).await?;
    let mut tiers = Vec::new();
    let scale = values::base_scale()?;
    for row in db::query!(
        "SELECT customer_group_id,qty,value_type,value FROM product_customer_group_prices WHERE product_id={id} ORDER BY customer_group_id NULLS FIRST,qty,id"
    )
    .select()
    .await?
    {
        let value = row.try_get::<Option<Decimal>>("value")?.unwrap_or_default();
        let mut tier = json!({"group_id":row.try_get::<Option<u32>>("customer_group_id")?,"qty":row.try_get::<i32>("qty")?});
        if row.try_get::<String>("value_type")? == "discount" {
            tier["discount_percent"] = json!(value.to_f64());
        } else {
            tier["price_minor"] = json!(values::minor(&value, scale)?);
        }
        tiers.push(tier);
    }
    let categories =
        db::query!("SELECT category_id FROM product_categories WHERE product_id={id} ORDER BY category_id")
            .select()
            .await?
            .iter()
            .map(|row| Ok(format!("cat_{}", row.try_get::<u32>("category_id")?)))
            .collect::<Result<Vec<_>>>()?;
    let details = json!({
        "family_id":product.attribute_family_id.map(|f| format!("fam_{f}")),
        "visible_individually":is_truthy(&product.attribute_value("visible_individually").await?),
        "attributes":attributes,"translations":translations,"category_ids":categories,
        "images":images::list(id).await?,"tier_prices":tiers,
        "super_attributes":if product.parent_id.is_none() { axes.into_iter().map(|a| a.code).collect() } else { Vec::new() },
        "options":options.remove(&id).filter(|_| product.parent_id.is_some()).unwrap_or_else(|| json!({})),
        "variants":variants.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    });
    if let (Some(item), Value::Object(details)) = (item.as_object_mut(), details) {
        item.extend(details);
    }
    Ok(item)
}

async fn select(
    ctx: &Context,
    id: Option<u32>,
    parent: Option<u32>,
    after: i64,
    take: i64,
) -> Result<Vec<(u32, Value)>> {
    let ch = ctx.channel;
    let channel = &ctx.code;
    let sku = ctx.q("sku");
    let ean = ctx.q("ean");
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
        WHERE p.id>{after} AND ({id}::bigint IS NULL OR p.id={id}) AND ({parent}::bigint IS NULL OR p.parent_id={parent}) AND ({sku}::text IS NULL OR p.sku={sku})
        AND ({ean}::text IS NULL OR a.ean={ean}) ORDER BY p.id LIMIT {take}").select().await?;
    let mut items = Vec::new();
    for row in rows {
        let id = row.try_get::<u32>("id")?;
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
        let item = json!({"id":format!("prod_{id}"),"variant_id":format!("var_{id}"),"parent_id":row.try_get::<Option<u32>>("parent_id")?.map(|p|format!("prod_{p}")),
            "sku":row.try_get::<String>("sku")?,"ean":row.try_get::<Option<String>>("ean")?,"type":row.try_get::<String>("type")?,
            "active":row.try_get::<Option<bool>>("enabled")?.unwrap_or_default(),"channel":channel,"revision":row.try_get::<i64>("revision")?,
            "tax_category_id":row.try_get::<Option<i32>>("tax")?,"price":amount(row.try_get("price")?)?,
            "special_price":amount(row.try_get("special")?)?,"special_from":row.try_get::<Option<String>>("starts")?,
            "special_to":row.try_get::<Option<String>>("ends")?,"group_prices":groups});
        items.push((id, item));
    }
    Ok(items)
}

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    let product = products::lock(ctx, "shared_or_composite_price").await?;
    if !matches!(product.r#type.as_str(), "simple" | "virtual" | "downloadable") {
        return Err(problem(409, "shared_or_composite_price"));
    }
    let id = product.id;
    let code = core::current().base_currency_code();
    if ctx.string("currency")? != code {
        return Err(problem(409, "base_currency_required"));
    }
    let scale = values::base_scale()?;
    let from_minor = |n: i64| values::major(n, scale);
    let mut data = json!({"channel":ctx.code,"price":from_minor(ctx.number("price_minor")?)});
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
    if let Some(tiers) = ctx.body["tier_prices"].as_array() {
        save_tiers(&updated, tiers, scale).await?;
    }
    products::settle(&updated, false).await?;
    Ok(ok(show(ctx, id).await?))
}

/// The prices of customer groups and quantities as the whole set. A row of the same group and
/// quantity keeps its id.
async fn save_tiers(product: &Product, tiers: &[Value], scale: u32) -> Result<()> {
    let pid = product.id;
    let mut groups = BTreeSet::new();
    for row in db::query!("SELECT id FROM customer_groups").select().await? {
        groups.insert(row.try_get::<u32>("id")?);
    }
    let mut stored: HashMap<(Option<u32>, i64), u32> = HashMap::new();
    for row in db::query!(
        "SELECT id,customer_group_id,qty FROM product_customer_group_prices WHERE product_id={pid} ORDER BY id"
    )
    .select()
    .await?
    {
        stored.insert(
            (row.try_get("customer_group_id")?, i64::from(row.try_get::<i32>("qty")?)),
            row.try_get("id")?,
        );
    }
    let mut rows = json!({});
    let mut seen = BTreeSet::new();
    for (n, tier) in tiers.iter().enumerate() {
        let at = format!("/tier_prices/{n}");
        let group = tier["group_id"].as_i64().and_then(|g| u32::try_from(g).ok());
        if tier["group_id"].is_null() == group.is_some() || group.is_some_and(|g| !groups.contains(&g)) {
            return Err(refused("invalid_customer_group", format!("{at}/group_id"), "unknown"));
        }
        let qty = tier["qty"].as_i64().ok_or_else(invalid)?;
        if !seen.insert((group, qty)) {
            return Err(refused("invalid_input", at, "duplicate"));
        }
        let (kind, value) = match (tier["price_minor"].as_i64(), tier["discount_percent"].as_f64()) {
            (Some(minor), None) => ("fixed", json!(values::major(minor, scale))),
            (None, Some(percent)) => ("discount", json!(percent)),
            _ => return Err(refused("invalid_input", at, "price_or_discount")),
        };
        let key = stored
            .get(&(group, qty))
            .map_or_else(|| format!("price_{n}"), u32::to_string);
        rows[key] = json!({"customer_group_id":group,"qty":qty,"value_type":kind,"value":value});
    }
    repository::save_customer_group_prices(&json!({"customer_group_prices":rows}), product).await
}
