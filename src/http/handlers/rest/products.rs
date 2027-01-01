//! Cards and variants published by an external system. A card belongs to the channel that created
//! it; a product of several channels is only changed in the panel.
use super::{
    values::{self, Entry, refused},
    *,
};
use crate::{
    attribute::attributes::family_attributes,
    catalog_rule,
    events::{ProductCreated, ProductUpdated},
    models::{
        attribute::{Attribute, AttributeFamily},
        product::Product,
    },
    product::{
        configurable::super_attributes_of,
        data::product_channel_ids,
        indexers::{InventoryIndexer, PriceIndexer},
        listeners::all_related_product_ids,
        repository, types,
    },
    support::core::rules::Slug,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    match ctx.op {
        Op::CreateProduct => create(ctx).await,
        Op::CreateVariants => add_variants(ctx).await,
        Op::UpdateProduct => update(ctx).await,
        Op::SetCategories => categorize(ctx).await,
        _ => publish(ctx).await,
    }
}

/// The product of the command. Its card is locked first, so commands on one card wait for each other.
pub(super) async fn lock(ctx: &Context, shared: &'static str) -> Result<Product> {
    let id = ctx.id("product_id", "prod_")?;
    let locked = async |id: u32| {
        Product::query()
            .filter(Product::id.eq(id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(missing)
    };
    let mut product = Product::find(id).await?.ok_or_else(missing)?;
    let card = locked(product.parent_id.unwrap_or(id)).await?;
    product = if card.id == id { card } else { locked(id).await? };
    let channels = product_channel_ids(product.parent_id.unwrap_or(id)).await?;
    if !channels.contains(&ctx.channel) {
        return Err(missing());
    }
    if channels.len() != 1 {
        return Err(problem(409, shared));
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
        return Err(Problem {
            status: 409,
            code: "product_revision_changed",
            extra: json!({"current_revision":version}),
        }
        .into());
    }
    Ok(product)
}

/// Brings the indexes up to date before the receipt is read, so its revision stays the last one.
/// The events then do after the commit what they do for a product saved in the panel.
pub(super) async fn settle(product: &Product, created: bool) -> Result<()> {
    catalog_rule::index::reindex_product(product).await?;
    let mut ids = all_related_product_ids(product).await?;
    ids.extend(repository::composite_parent_ids(&[product.id]).await?);
    let related = Product::query()
        .filter(Product::id.is_in(ids))
        .order_by(Product::id)
        .get()
        .await?;
    InventoryIndexer.reindex_rows(&related).await?;
    PriceIndexer.reindex_rows(&related).await?;
    let product = product.clone();
    if created {
        ProductCreated { product }.dispatch().await?;
    } else {
        ProductUpdated { product }.dispatch().await?;
    }
    Ok(())
}

/// The state of the product, and of the variants the command created.
pub(super) async fn receipt(ctx: &Context, id: u32, variants: &[u32]) -> Result<Value> {
    let (ch, channel) = (ctx.channel, &ctx.code);
    let mut ids = vec![id];
    ids.extend(variants);
    let mut items = BTreeMap::new();
    for row in db::query!(
        "SELECT p.id,p.parent_id,p.type,p.sku,coalesce(v.revision,1) AS revision,coalesce(a.enabled,false) AS enabled,coalesce(a.listed,false) AS listed
        FROM products p LEFT JOIN rr_api_versions v ON v.channel_id={ch} AND v.kind='product' AND v.resource_id=p.id
        LEFT JOIN LATERAL (SELECT bool_or(boolean_value) FILTER(WHERE code='status') AS enabled,
          bool_or(boolean_value) FILTER(WHERE code='visible_individually') AS listed
          FROM product_attribute_values x JOIN attributes b ON b.id=x.attribute_id
          WHERE x.product_id=p.id AND (x.channel IS NULL OR x.channel={channel})) a ON true
        WHERE p.id IN ({...ids})"
    )
    .select()
    .await?
    {
        let id: u32 = row.try_get("id")?;
        items.insert(
            id,
            json!({"id":format!("prod_{id}"),"variant_id":format!("var_{id}"),
            "parent_id":row.try_get::<Option<u32>>("parent_id")?.map(|p| format!("prod_{p}")),
            "sku":row.try_get::<String>("sku")?,"type":row.try_get::<String>("type")?,
            "active":row.try_get::<bool>("enabled")?,"visible_individually":row.try_get::<bool>("listed")?,
            "revision":row.try_get::<i64>("revision")?}),
        );
    }
    let mut item = items.remove(&id).ok_or_else(missing)?;
    if matches!(ctx.op, Op::CreateProduct | Op::CreateVariants) {
        item["variants"] = variants.iter().filter_map(|id| items.remove(id)).collect();
    }
    Ok(item)
}

/// What every product of one command is checked against.
struct Catalog {
    family_id: u32,
    family: Vec<Attribute>,
    /// The attributes that tell the variants apart.
    axes: Vec<Attribute>,
    locales: Vec<String>,
    options: std::collections::HashMap<u32, u32>,
    scale: u32,
}

impl Catalog {
    async fn of(ctx: &Context, card: &Product) -> Result<Self> {
        Ok(Self {
            family_id: card
                .attribute_family_id
                .ok_or_else(|| problem(409, "family_required"))?,
            family: family_attributes(card.attribute_family_id).await?,
            axes: super_attributes_of(card).await?,
            locales: values::locales(ctx)?,
            options: values::options_in(&ctx.body).await?,
            scale: values::base_scale()?,
        })
    }

    fn writable(&self, kind: &str) -> Vec<Attribute> {
        let axes: Vec<String> = self.axes.iter().map(|a| a.code.clone()).collect();
        values::of_type(&self.family, kind, &axes)
    }

    fn entries(&self, body: &Value, at: &str, kind: &str) -> Result<Vec<Entry>> {
        values::entries(body, at, &self.writable(kind), &self.locales, &self.options, self.scale)
    }

    /// The values a new product has next to those the command gives.
    fn new_entries(&self, body: &Value, at: &str, kind: &str, active: bool, listed: bool) -> Result<Vec<Entry>> {
        let mut entries = self.entries(body, at, kind)?;
        let defaults = [
            ("weight", json!("0"), kind != "configurable"),
            ("guest_checkout", json!(true), at.is_empty()),
        ];
        for (code, value, applies) in defaults {
            if applies
                && !entries.iter().any(|e| e.attribute.code == code)
                && self.writable(kind).iter().any(|a| a.code == code)
            {
                entries.extend(values::managed_entry(&self.family, code, value, at));
            }
        }
        if let Some(minor) = body["price_minor"].as_i64() {
            let pointer = format!("{at}/price_minor");
            if kind == "configurable" {
                return Err(refused("invalid_input", pointer, "not_applicable"));
            }
            entries.push(values::price_entry(&self.family, minor, self.scale, &pointer)?);
        }
        for (code, value) in [
            ("sku", body["sku"].clone()),
            ("status", json!(active)),
            ("visible_individually", json!(listed)),
        ] {
            entries.extend(values::managed_entry(
                &self.family,
                code,
                value,
                &format!("{at}/{code}"),
            ));
        }
        Ok(entries)
    }

    /// Refuses to sell a product a buyer would see without one of its required values.
    async fn complete(&self, ctx: &Context, products: &[(Product, String)]) -> Result<()> {
        if products.is_empty() {
            return Ok(());
        }
        let current = core::current();
        let locale = current
            .channel_by_id(ctx.channel)
            .and_then(|channel| current.channel_default_locale(channel))
            .map(|locale| locale.code.clone())
            .ok_or_else(missing)?;
        let channel = &ctx.code;
        let ids: Vec<u32> = products.iter().map(|(p, _)| p.id).collect();
        let mut stored = HashSet::new();
        for row in db::query!(
            "SELECT product_id,attribute_id FROM product_attribute_values WHERE product_id IN ({...ids})
            AND (channel IS NULL OR channel={channel}) AND (locale IS NULL OR locale={locale})
            AND coalesce(text_value,boolean_value::text,integer_value::text,float_value::text,date_value::text,datetime_value::text,'')<>''"
        )
        .select()
        .await?
        {
            stored.insert((row.try_get::<u32>("product_id")?, row.try_get::<u32>("attribute_id")?));
        }
        let mut errors = Vec::new();
        for (product, at) in products {
            let skipped = types::skip_attributes(&product.r#type);
            let mut required = self.writable(&product.r#type);
            required.retain(|a| a.is_required);
            required.extend(
                self.family
                    .iter()
                    .filter(|a| a.code == "price" && !skipped.contains(&"price"))
                    .cloned(),
            );
            for attribute in required.iter().filter(|a| !stored.contains(&(product.id, a.id))) {
                let code = &attribute.code;
                let pointer = match code.as_str() {
                    "price" => format!("{at}/price_minor"),
                    _ if attribute.value_per_locale => format!("{at}/translations/{locale}/{code}"),
                    _ => format!("{at}/attributes/{code}"),
                };
                errors.push(json!({"pointer":pointer,"code":"required"}));
            }
        }
        if errors.is_empty() {
            return Ok(());
        }
        errors.truncate(100);
        Err(Problem {
            status: 409,
            code: "product_incomplete",
            extra: json!({"errors":errors}),
        }
        .into())
    }
}

/// Prices are a separate scope, and always in the base currency.
fn may_price(ctx: &Context) -> Result<()> {
    let priced = |body: &Value| body.get("price_minor").is_some();
    let variants = ctx.body["variants"].as_array();
    if !priced(&ctx.body) && !variants.is_some_and(|items| items.iter().any(priced)) {
        return Ok(());
    }
    if !ctx.can("prices:write") {
        return Err(problem(403, "forbidden"));
    }
    if ctx.body["currency"].as_str() != Some(&core::current().base_currency_code()) {
        return Err(problem(409, "base_currency_required"));
    }
    Ok(())
}

fn taken(code: &'static str, pointer: String, existing: Value) -> laravel::Error {
    Problem {
        status: 409,
        code,
        extra: json!({"existing":existing,"errors":[{"pointer":pointer,"code":"taken"}]}),
    }
    .into()
}

/// Claims the SKUs of the command. One that exists is named with its revision, so the client can
/// go on with an update.
async fn claim_skus(ctx: &Context) -> Result<()> {
    let mut skus: Vec<(&str, String)> = Vec::new();
    skus.extend(ctx.body["sku"].as_str().map(|sku| (sku, "/sku".to_owned())));
    for (n, variant) in ctx.body["variants"].as_array().into_iter().flatten().enumerate() {
        skus.push((
            variant["sku"].as_str().ok_or_else(invalid)?,
            format!("/variants/{n}/sku"),
        ));
    }
    let mut unique = BTreeSet::new();
    for (sku, pointer) in &skus {
        if !Slug::matches(sku) {
            return Err(refused("invalid_sku", pointer.clone(), "format"));
        }
        if !unique.insert(*sku) {
            return Err(refused("invalid_sku", pointer.clone(), "duplicate"));
        }
    }
    if unique.is_empty() {
        return Ok(());
    }
    values::reserve(unique.iter().map(|sku| format!("sku:{sku}")).collect()).await?;
    let names: Vec<&str> = unique.into_iter().collect();
    let ch = ctx.channel;
    let Some(row) = db::query!(
        "SELECT p.id,p.parent_id,p.type,p.sku,f.sku AS taken,coalesce(v.revision,1) AS revision,
        EXISTS(SELECT 1 FROM product_channels c WHERE c.product_id=coalesce(p.parent_id,p.id) AND c.channel_id={ch}) AS visible
        FROM (SELECT id,sku FROM products WHERE sku IN ({...names})
          UNION SELECT product_id,text_value FROM product_attribute_values
          WHERE attribute_id=(SELECT id FROM attributes WHERE code='sku') AND length(text_value)<128 AND text_value IN ({...names})) f
        JOIN products p ON p.id=f.id
        LEFT JOIN rr_api_versions v ON v.channel_id={ch} AND v.kind='product' AND v.resource_id=p.id ORDER BY p.id LIMIT 1"
    )
    .select_one()
    .await?
    else {
        return Ok(());
    };
    let sku: String = row.try_get("taken")?;
    let pointer = skus
        .into_iter()
        .find(|(name, _)| *name == sku)
        .map(|(_, pointer)| pointer)
        .unwrap_or_default();
    if !row.try_get::<bool>("visible")? {
        return Err(Problem {
            status: 409,
            code: "sku_unavailable",
            extra: json!({"errors":[{"pointer":pointer,"code":"taken"}]}),
        }
        .into());
    }
    let id: u32 = row.try_get("id")?;
    Err(taken(
        "sku_exists",
        pointer,
        existing(
            id,
            row.try_get("parent_id")?,
            &row.try_get::<String>("sku")?,
            row.try_get("revision")?,
        ),
    ))
}

fn existing(id: u32, parent: Option<u32>, sku: &str, revision: i64) -> Value {
    json!({"id":format!("prod_{id}"),"variant_id":format!("var_{id}"),"parent_id":parent.map(|p| format!("prod_{p}")),
        "sku":sku,"revision":revision})
}

async fn create(ctx: &Context) -> Result<Reply> {
    may_price(ctx)?;
    claim_skus(ctx).await?;
    let kind = ctx.string("type")?;
    let unknown = || refused("invalid_family", "/family_id".to_owned(), "unknown");
    let family_id = parse_id(ctx.string("family_id")?, "fam_").map_err(|_| unknown())?;
    AttributeFamily::find(family_id).await?.ok_or_else(unknown)?;
    let family = family_attributes(Some(family_id)).await?;
    let axes = axes(&ctx.body, kind, &family)?;
    let catalog = Catalog {
        family_id,
        family,
        axes,
        locales: values::locales(ctx)?,
        options: values::options_in(&ctx.body).await?,
        scale: values::base_scale()?,
    };
    let active = ctx.body["active"].as_bool().unwrap_or(false);
    let listed = ctx.body["visible_individually"].as_bool().unwrap_or(true);
    let mut entries = catalog.new_entries(&ctx.body, "", kind, active, listed)?;
    entries.extend(values::tax_entry(&ctx.body, &catalog.family).await?);
    let categories = categories(ctx).await?;

    let card = insert(ctx, &catalog, kind, ctx.string("sku")?, None).await?;
    for axis in &catalog.axes {
        let (pid, attribute) = (card.id, axis.id);
        db::query!("INSERT INTO product_super_attributes(product_id,attribute_id) VALUES({pid},{attribute})")
            .statement()
            .await?;
    }
    values::reserve_values(entries.iter()).await?;
    values::save(ctx, &card, &entries).await?;
    repository::sync("product_categories", "product_id", "category_id", card.id, &categories).await?;
    if active {
        catalog.complete(ctx, &[(card.clone(), String::new())]).await?;
    }
    let variants = create_variants(ctx, &catalog, &card).await?;
    settle(&card, true).await?;
    Ok(created(
        receipt(ctx, card.id, &variants).await?,
        format!("/api/v1/admin/products/prod_{}", card.id),
    ))
}

/// The super attributes of a configurable card: selects of its family made for that.
fn axes(body: &Value, kind: &str, family: &[Attribute]) -> Result<Vec<Attribute>> {
    let codes = body["super_attributes"].as_array();
    if kind != "configurable" {
        for field in ["super_attributes", "variants"] {
            if body.get(field).is_some() {
                return Err(refused("invalid_input", format!("/{field}"), "not_applicable"));
            }
        }
        return Ok(Vec::new());
    }
    let codes = codes
        .filter(|codes| !codes.is_empty())
        .ok_or_else(|| refused("invalid_super_attribute", "/super_attributes".to_owned(), "required"))?;
    let mut axes: Vec<Attribute> = Vec::new();
    for (n, code) in codes.iter().enumerate() {
        let bad = |reason| refused("invalid_super_attribute", format!("/super_attributes/{n}"), reason);
        let attribute = family
            .iter()
            .find(|a| code == a.code.as_str() && a.is_configurable && a.r#type == "select")
            .ok_or_else(|| bad("unknown"))?;
        if axes.iter().any(|a| a.id == attribute.id) {
            return Err(bad("duplicate"));
        }
        axes.push(attribute.clone());
    }
    Ok(axes)
}

/// The product row in the command's channel, with an empty stock item in each of its active sources.
async fn insert(ctx: &Context, catalog: &Catalog, kind: &str, sku: &str, parent: Option<u32>) -> Result<Product> {
    let mut data = json!({"type":kind,"sku":sku,"attribute_family_id":catalog.family_id});
    if let Some(parent) = parent {
        data["parent_id"] = json!(parent);
    }
    let product = repository::create_in_channels(&data, &[ctx.channel]).await?;
    if kind != "configurable" {
        let (pid, ch) = (product.id, ctx.channel);
        let sources = db::query!(
            "INSERT INTO product_inventories(product_id,inventory_source_id,vendor_id,qty)
            SELECT {pid},s.id,0,0 FROM channel_inventory_sources c JOIN inventory_sources s ON s.id=c.inventory_source_id
            WHERE c.channel_id={ch} AND s.status ORDER BY s.id"
        )
        .update()
        .await?;
        if sources == 0 {
            return Err(problem(409, "no_inventory_source"));
        }
    }
    Ok(product)
}

async fn create_variants(ctx: &Context, catalog: &Catalog, card: &Product) -> Result<Vec<u32>> {
    let Some(variants) = ctx.body["variants"].as_array().filter(|v| !v.is_empty()) else {
        return Ok(Vec::new());
    };
    let mut combinations = combinations(ctx, catalog, card).await?;
    let mut drafts = Vec::new();
    for (n, body) in variants.iter().enumerate() {
        let at = format!("/variants/{n}");
        let mut chosen = Vec::new();
        let given = body["options"].as_object().ok_or_else(invalid)?;
        for (code, value) in given {
            let pointer = format!("{at}/options/{code}");
            let axis = catalog
                .axes
                .iter()
                .find(|a| &a.code == code)
                .ok_or_else(|| refused("invalid_option", pointer.clone(), "not_super_attribute"))?;
            let option = values::option_of(axis, value, &catalog.options)
                .ok_or_else(|| refused("invalid_option", pointer, "unknown"))?;
            chosen.push((axis.id, option));
        }
        if chosen.len() != catalog.axes.len() {
            return Err(refused("invalid_option", format!("{at}/options"), "required"));
        }
        chosen.sort_unstable();
        let sku = body["sku"].as_str().ok_or_else(invalid)?;
        if let Some(twin) = combinations.insert(chosen.clone(), Value::Null) {
            return Err(if twin.is_null() {
                refused("invalid_option", format!("{at}/options"), "duplicate")
            } else {
                taken("variant_exists", format!("{at}/options"), twin)
            });
        }
        let active = body["active"].as_bool().unwrap_or(true);
        let mut entries = catalog.new_entries(body, &at, "simple", active, false)?;
        for (axis, option) in chosen {
            let axis = catalog.axes.iter().find(|a| a.id == axis).ok_or_else(invalid)?;
            entries.extend(values::managed_entry(
                &catalog.family,
                &axis.code,
                json!(option),
                &format!("{at}/options/{}", axis.code),
            ));
        }
        entries.extend(values::addresses(
            &catalog.writable("simple"),
            &entries,
            &catalog.locales,
            sku,
            &at,
        ));
        drafts.push((sku, at, active, entries));
    }
    values::reserve_values(drafts.iter().flat_map(|(.., entries)| entries)).await?;
    let inherited: Vec<u32> = catalog
        .writable("simple")
        .iter()
        .filter(|a| a.is_required && !a.is_unique)
        .chain(catalog.family.iter().filter(|a| a.code == "tax_category_id"))
        .map(|a| a.id)
        .collect();
    let mut ids = Vec::new();
    let mut active_ones = Vec::new();
    for (sku, at, active, entries) in drafts {
        let variant = insert(ctx, catalog, "simple", sku, Some(card.id)).await?;
        values::save(ctx, &variant, &entries).await?;
        values::inherit(card, &variant, &inherited).await?;
        ids.push(variant.id);
        if active {
            active_ones.push((variant, at));
        }
    }
    catalog.complete(ctx, &active_ones).await?;
    Ok(ids)
}

/// The option of every super attribute the card's variants already have.
async fn combinations(ctx: &Context, catalog: &Catalog, card: &Product) -> Result<BTreeMap<Vec<(u32, u32)>, Value>> {
    let (pid, ch) = (card.id, ctx.channel);
    let axes: Vec<u32> = catalog.axes.iter().map(|a| a.id).collect();
    if axes.is_empty() {
        return Err(problem(409, "card_required"));
    }
    let mut variants: BTreeMap<u32, (Vec<(u32, u32)>, Value)> = BTreeMap::new();
    for row in db::query!(
        "SELECT p.id,p.sku,coalesce(r.revision,1) AS revision,v.attribute_id,v.integer_value FROM products p
        JOIN product_attribute_values v ON v.product_id=p.id AND v.integer_value IS NOT NULL AND v.attribute_id IN ({...axes})
        LEFT JOIN rr_api_versions r ON r.channel_id={ch} AND r.kind='product' AND r.resource_id=p.id
        WHERE p.parent_id={pid} ORDER BY p.id,v.attribute_id"
    )
    .select()
    .await?
    {
        let id: u32 = row.try_get("id")?;
        let twin = existing(id, Some(pid), &row.try_get::<String>("sku")?, row.try_get("revision")?);
        variants
            .entry(id)
            .or_insert((Vec::new(), twin))
            .0
            .push((row.try_get("attribute_id")?, row.try_get("integer_value")?));
    }
    Ok(variants.into_values().collect())
}

async fn add_variants(ctx: &Context) -> Result<Reply> {
    may_price(ctx)?;
    claim_skus(ctx).await?;
    let card = lock(ctx, "shared_product").await?;
    if card.r#type != "configurable" {
        return Err(problem(409, "card_required"));
    }
    let catalog = Catalog::of(ctx, &card).await?;
    let variants = create_variants(ctx, &catalog, &card).await?;
    settle(&card, false).await?;
    Ok(created(
        receipt(ctx, card.id, &variants).await?,
        format!("/api/v1/admin/products/prod_{}", card.id),
    ))
}

async fn update(ctx: &Context) -> Result<Reply> {
    let product = lock(ctx, "shared_product").await?;
    let family = family_attributes(product.attribute_family_id).await?;
    let mut entries = values::entries(
        &ctx.body,
        "",
        &values::of_product(&product).await?,
        &values::locales(ctx)?,
        &values::options_in(&ctx.body).await?,
        values::base_scale()?,
    )?;
    let tax = values::tax_entry(&ctx.body, &family).await?;
    if let Some(tax) = tax.as_ref().filter(|_| product.r#type == "configurable") {
        // The panel keeps one tax category for the card and everything sold from it.
        for variant in product.variants().get().await? {
            values::save(ctx, &variant, std::slice::from_ref(tax)).await?;
        }
    }
    entries.extend(tax);
    if entries.is_empty() {
        return Err(invalid());
    }
    values::reserve_values(entries.iter()).await?;
    values::save(ctx, &product, &entries).await?;
    settle(&product, false).await?;
    Ok(ok(receipt(ctx, product.id, &[]).await?))
}

/// The categories of the command, all from the tree of its channel.
async fn categories(ctx: &Context) -> Result<Vec<u32>> {
    let mut ids = Vec::new();
    for (n, value) in ctx.body["category_ids"].as_array().into_iter().flatten().enumerate() {
        let bad = |reason| refused("invalid_category", format!("/category_ids/{n}"), reason);
        let id = value
            .as_str()
            .and_then(|s| parse_id(s, "cat_").ok())
            .ok_or_else(|| bad("unknown"))?;
        if ids.contains(&id) {
            return Err(bad("duplicate"));
        }
        ids.push(id);
    }
    if ids.is_empty() {
        return Ok(ids);
    }
    let ch = ctx.channel;
    let known = db::query!(
        "SELECT c.id FROM categories c JOIN channels h ON h.id={ch} JOIN categories r ON r.id=h.root_category_id
        WHERE c._lft BETWEEN r._lft AND r._rgt AND c.id IN ({...ids})"
    )
    .select()
    .await?
    .iter()
    .map(|row| row.try_get::<u32>("id"))
    .collect::<Result<HashSet<_>, _>>()?;
    if let Some(n) = ids.iter().position(|id| !known.contains(id)) {
        return Err(refused("invalid_category", format!("/category_ids/{n}"), "unknown"));
    }
    Ok(ids)
}

async fn categorize(ctx: &Context) -> Result<Reply> {
    let card = lock(ctx, "shared_product").await?;
    if card.parent_id.is_some() {
        return Err(problem(409, "card_required"));
    }
    let ids = categories(ctx).await?;
    repository::sync("product_categories", "product_id", "category_id", card.id, &ids).await?;
    settle(&card, false).await?;
    Ok(ok(receipt(ctx, card.id, &[]).await?))
}

/// Withdraws a product from sale or puts it back. Its identifiers, orders and history stay.
async fn publish(ctx: &Context) -> Result<Reply> {
    let product = lock(ctx, "shared_product").await?;
    let card = match product.parent_id {
        Some(id) => Product::find_or_fail(id).await?,
        None => product.clone(),
    };
    let catalog = Catalog::of(ctx, &card).await?;
    let entries: Vec<Entry> = [("status", "active"), ("visible_individually", "visible_individually")]
        .into_iter()
        .filter_map(|(code, field)| {
            let value = ctx.body.get(field)?.clone();
            values::managed_entry(&catalog.family, code, value, &format!("/{field}"))
        })
        .collect();
    if ctx.body["active"] == true {
        catalog.complete(ctx, &[(product.clone(), String::new())]).await?;
    }
    values::save(ctx, &product, &entries).await?;
    settle(&product, false).await?;
    Ok(ok(receipt(ctx, product.id, &[]).await?))
}
