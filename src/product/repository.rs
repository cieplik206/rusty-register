//! Port of `packages/Webkul/Product/src/Repositories/ProductRepository.php`.

use laravel::db::{self, Values, col};
use laravel::http::client::Attachment;
use laravel::storage;
use serde_json::{Map, Value};

use super::product_media::{MediaData, MediaFile, MediaUpload};
use super::{
    attribute_values, bundle_options, configurable, customizable_options, downloadable, product_images, product_videos,
};
use crate::attribute::attributes::find_by_codes;
use crate::models::attribute::AttributeFamily;
use crate::models::product::Product;
use crate::product::data::{sql_value, to_number};
use crate::support::core;
use crate::support::core::config::display;

/// The files a request uploaded, each under its input name (`images.files.image_0`,
/// `variants.12.images.files.image_0`).
pub type Uploads = [(String, Attachment)];

/// Port of `Webkul\Product\Repositories\ProductRepository::create`: `$typeInstance->create($data)`.
pub async fn create(data: &Value) -> laravel::Result<Product> {
    let product = create_model(data).await?;

    if product.r#type == "configurable" {
        configurable::create(&product, data).await?;
    }

    Ok(product)
}

/// Port of `AbstractType::create`: the product over `Product::$fillable`, in the default channel.
pub(super) async fn create_model(data: &Value) -> laravel::Result<Product> {
    let channels: Vec<u32> = core::load()
        .await?
        .default_channel()
        .map(|channel| channel.id)
        .into_iter()
        .collect();

    create_in_channels(data, &channels).await
}

/// The product over `Product::$fillable`, in the channels.
pub(crate) async fn create_in_channels(data: &Value, channels: &[u32]) -> laravel::Result<Product> {
    let mut values = Values::new()
        .set("created_at", laravel::now().timestamp())
        .set("updated_at", laravel::now().timestamp());

    for column in ["type", "attribute_family_id", "sku", "parent_id"] {
        if let Some(value) = data.get(column) {
            values = values.set(column, sql_value(value));
        }
    }

    let id = db::table("products").insert_get_id(values, "id").await?;
    let product = Product::find_or_fail(u32::try_from(id).unwrap_or_default()).await?;

    sync("product_channels", "product_id", "channel_id", product.id, channels).await?;

    Ok(product)
}

/// Port of the repository's `delete($id)`: the product, and through the `ProductObserver` the
/// folder of its media.
pub async fn delete(id: u32) -> laravel::Result<()> {
    let product = Product::find_or_fail(id).await?;

    delete_products(&[product.id]).await?;
    storage::delete_directory(&format!("products/{}", product.id)).await?;
    Ok(())
}

pub(crate) async fn delete_products(ids: &[u32]) -> laravel::Result<()> {
    db::transaction(async |_| {
        let mut products = db::table("products")
            .filter(col("parent_id").is_in(ids))
            .pluck::<u32>("id")
            .await?;
        products.extend_from_slice(ids);
        for id in db::table("product_images")
            .filter(col("product_id").is_in(products.as_slice()))
            .order_by("id")
            .lock_for_update()
            .pluck::<u32>("id")
            .await?
        {
            super::media_variants::forget(id).await?;
        }
        db::table("products").filter(col("id").is_in(ids)).delete().await?;
        Ok(())
    })
    .await?;
    Ok(())
}

/// Port of `Webkul\Product\Repositories\ProductRepository::update`: saves the product's
/// attribute values (for the `channel` and `locale` in the data), relations and inventories.
pub async fn update(data: Value, id: u32) -> laravel::Result<Product> {
    update_with(data, id, &[], &[]).await
}

/// Port of `ProductRepository::update($data, $id, $attributes)` with the request's uploads: when
/// `attributes` are named, only their values are saved.
pub async fn update_with(data: Value, id: u32, attributes: &[&str], uploads: &Uploads) -> laravel::Result<Product> {
    let product = Product::find_or_fail(id).await?;

    db::transaction(async |_| update_type(&product, &data, attributes, uploads).await).await?;

    Product::find_or_fail(id).await
}

/// `$product->getTypeInstance()->update($data, $id, $attributes)`: the common
/// `AbstractType::update`, then what the product's type saves of its own. A grouped product
/// hands its parent no attributes, so it is saved whole either way.
async fn update_type(product: &Product, data: &Value, attributes: &[&str], uploads: &Uploads) -> laravel::Result<()> {
    update_columns(product, data).await?;

    if !attributes.is_empty() && product.r#type != "grouped" {
        let codes: Vec<String> = attributes.iter().map(|code| (*code).to_owned()).collect();

        return attribute_values::save_values(data, product, &find_by_codes(&codes).await?, uploads, "").await;
    }

    let family_attributes = match product.attribute_family_id {
        Some(family_id) => {
            AttributeFamily::find_or_fail(family_id)
                .await?
                .custom_attributes()
                .await?
        }
        None => Vec::new(),
    };

    attribute_values::save_values(data, product, &family_attributes, uploads, "").await?;

    let mut channels = ids(&data["channels"]);

    if channels.is_empty()
        && let Some(channel) = core::load().await?.default_channel()
    {
        channels.push(channel.id);
    }

    sync("product_channels", "product_id", "channel_id", product.id, &channels).await?;
    sync(
        "product_categories",
        "product_id",
        "category_id",
        product.id,
        &ids(&data["categories"]),
    )
    .await?;
    sync(
        "product_up_sells",
        "parent_id",
        "child_id",
        product.id,
        &ids(&data["up_sells"]),
    )
    .await?;
    sync(
        "product_cross_sells",
        "parent_id",
        "child_id",
        product.id,
        &ids(&data["cross_sells"]),
    )
    .await?;
    sync(
        "product_relations",
        "parent_id",
        "child_id",
        product.id,
        &ids(&data["related_products"]),
    )
    .await?;

    save_inventories(data, product).await?;

    product_images::upload(&media_data(data, "images", uploads, ""), product, "images").await?;
    product_videos::upload(&media_data(data, "videos", uploads, ""), product, "videos").await?;

    save_customer_group_prices(data, product).await?;

    if !attributes.is_empty() {
        return Ok(());
    }

    match product.r#type.as_str() {
        "simple" | "virtual" => customizable_options::save_customizable_options(data.clone(), product).await,
        "grouped" => save_grouped_products(data, product).await,
        "bundle" => bundle_options::save_bundle_options(data, product).await,
        "downloadable" => {
            downloadable::save_links(data, product).await?;
            downloadable::save_samples(data, product).await
        }
        "configurable" => configurable::update(product, data, uploads).await,
        "booking" if core::current().request().route_name.as_deref() != Some("admin.catalog.products.mass_update") => {
            super::booking::save(data, product.id).await
        }
        _ => Ok(()),
    }
}

/// `$product->update($data)` over `Product::$fillable`, touching `updated_at` only when a column
/// changes.
pub(super) async fn update_columns(product: &Product, data: &Value) -> laravel::Result<()> {
    let current = serde_json::to_value(product)?;
    let mut values = Values::new();
    let mut dirty = false;

    for column in ["type", "attribute_family_id", "sku", "parent_id"] {
        let Some(value) = data.get(column) else {
            continue;
        };

        if display(value) != display(&current[column]) || value.is_null() != current[column].is_null() {
            values = values.set(column, sql_value(value));
            dirty = true;
        }
    }

    if dirty {
        db::table("products")
            .filter(col("id").eq(product.id))
            .update(values.set("updated_at", laravel::now().timestamp()))
            .await?;
    }

    Ok(())
}

/// `$relation->sync($ids)`: detaches the rows the ids leave out and attaches the missing ones.
pub(crate) async fn sync(
    table: &str,
    parent_key: &str,
    related_key: &str,
    parent_id: u32,
    related_ids: &[u32],
) -> laravel::Result<()> {
    let current: Vec<u32> = db::table(table)
        .filter(col(parent_key).eq(parent_id))
        .pluck(related_key)
        .await?;

    let detached: Vec<u32> = current.iter().copied().filter(|id| !related_ids.contains(id)).collect();

    if !detached.is_empty() {
        db::table(table)
            .filter(col(parent_key).eq(parent_id))
            .filter(col(related_key).is_in(detached.as_slice()))
            .delete()
            .await?;
    }

    let mut attached: Vec<u32> = Vec::new();

    for id in related_ids {
        if !current.contains(id) && !attached.contains(id) {
            attached.push(*id);
        }
    }

    if !attached.is_empty() {
        db::table(table)
            .insert(
                attached
                    .into_iter()
                    .map(|id| Values::new().set(parent_key, parent_id).set(related_key, id))
                    .collect::<Vec<_>>(),
            )
            .await?;
    }

    Ok(())
}

/// Port of `ProductInventoryRepository::saveInventories`: the quantity of each inventory source
/// of the data, for its vendor.
pub async fn save_inventories(data: &Value, product: &Product) -> laravel::Result<()> {
    let Some(inventories) = data["inventories"].as_object() else {
        return Ok(());
    };

    let vendor_id = data["vendor_id"].as_i64().unwrap_or_default();

    for (inventory_source_id, qty) in inventories {
        let qty = to_number(qty).unwrap_or_default() as i64;

        let existing: Option<u32> = db::table("product_inventories")
            .filter(col("product_id").eq(product.id))
            .filter(col("inventory_source_id").eq(inventory_source_id.as_str()))
            .filter(col("vendor_id").eq(vendor_id))
            .value("id")
            .await?;

        match existing {
            Some(id) => {
                db::table("product_inventories")
                    .filter(col("id").eq(id))
                    .update(Values::new().set("qty", qty))
                    .await?;
            }
            None => {
                db::table("product_inventories")
                    .insert(vec![
                        Values::new()
                            .set("product_id", product.id)
                            .set("inventory_source_id", inventory_source_id.clone())
                            .set("vendor_id", vendor_id)
                            .set("qty", qty),
                    ])
                    .await?;
            }
        }
    }

    Ok(())
}

/// Port of `ProductCustomerGroupPriceRepository::saveCustomerGroupPrices`: updates the prices
/// sent by id, creates the `price_*` ones, and deletes the rest.
pub(crate) async fn save_customer_group_prices(data: &Value, product: &Product) -> laravel::Result<()> {
    let mut previous_ids: Vec<u64> = db::table("product_customer_group_prices")
        .filter(col("product_id").eq(product.id))
        .order_by("id")
        .pluck("id")
        .await?;

    if let Some(rows) = data["customer_group_prices"].as_object() {
        for (key, row) in rows {
            let customer_group_id = match &row["customer_group_id"] {
                Value::String(text) if text.is_empty() => Value::Null,
                other => other.clone(),
            };

            let unique_id = [
                display(&row["qty"]),
                product.id.to_string(),
                display(&customer_group_id),
            ]
            .into_iter()
            .filter(|part| !part.is_empty() && part != "0")
            .collect::<Vec<_>>()
            .join("|");

            let mut values = Values::new()
                .set("customer_group_id", sql_value(&customer_group_id))
                .set("unique_id", unique_id)
                .set("updated_at", laravel::now().timestamp());

            for column in ["qty", "value_type", "value"] {
                if let Some(value) = row.get(column) {
                    values = values.set(column, sql_value(value));
                }
            }

            if key.contains("price_") {
                db::table("product_customer_group_prices")
                    .insert(vec![
                        values
                            .set("product_id", product.id)
                            .set("created_at", laravel::now().timestamp()),
                    ])
                    .await?;

                continue;
            }

            if let Ok(id) = key.parse::<u64>() {
                previous_ids.retain(|previous_id| *previous_id != id);

                db::table("product_customer_group_prices")
                    .filter(col("id").eq(id))
                    .update(values)
                    .await?;
            }
        }
    }

    if !previous_ids.is_empty() {
        db::table("product_customer_group_prices")
            .filter(col("id").is_in(previous_ids.as_slice()))
            .delete()
            .await?;
    }

    Ok(())
}

/// Port of `ProductGroupedProductRepository::saveGroupedProducts`: updates the links sent by id,
/// creates the `link_*` ones (or updates the product's link to the same associated product), and
/// deletes the rest.
async fn save_grouped_products(data: &Value, product: &Product) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = db::table("product_grouped_products")
        .filter(col("product_id").eq(product.id))
        .order_by("id")
        .pluck("id")
        .await?;

    if let Some(links) = data["links"].as_object() {
        for (key, link) in links {
            let mut values = Values::new();

            for column in ["qty", "sort_order", "associated_product_id"] {
                if let Some(value) = link.get(column) {
                    values = values.set(column, sql_value(value));
                }
            }

            let id = if key.contains("link_") {
                db::table("product_grouped_products")
                    .filter(col("product_id").eq(product.id))
                    .filter(col("associated_product_id").eq(sql_value(&link["associated_product_id"])))
                    .value::<u32>("id")
                    .await?
            } else {
                key.parse::<u32>().ok()
            };

            match id {
                Some(id) => {
                    previous_ids.retain(|previous_id| *previous_id != id);

                    db::table("product_grouped_products")
                        .filter(col("id").eq(id))
                        .update(values)
                        .await?;
                }
                None if key.contains("link_") => {
                    db::table("product_grouped_products")
                        .insert(vec![values.set("product_id", product.id)])
                        .await?;
                }
                None => {}
            }
        }
    }

    if !previous_ids.is_empty() {
        db::table("product_grouped_products")
            .filter(col("id").is_in(previous_ids.as_slice()))
            .delete()
            .await?;
    }

    Ok(())
}

/// The ids of a posted list, as `sync` reads them.
fn ids(value: &Value) -> Vec<u32> {
    let items: Vec<&Value> = match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(items) => items.values().collect(),
        _ => Vec::new(),
    };

    items
        .into_iter()
        .filter_map(|item| to_number(item).map(|id| id as u32))
        .collect()
}

/// `$data[$type]` as the media repositories read it: the kept media's ids and their meta, and the
/// uploads sent under `{prefix}{type}.files.*`.
pub(super) fn media_data(data: &Value, upload_file_type: &str, uploads: &Uploads, prefix: &str) -> MediaData {
    let mut media = MediaData::new();
    let given = &data[upload_file_type];

    let mut files: Vec<(String, MediaFile)> = match &given["files"] {
        Value::Object(files) => files.keys().map(|key| (key.clone(), MediaFile::Existing)).collect(),
        Value::Array(files) => (0..files.len())
            .map(|index| (index.to_string(), MediaFile::Existing))
            .collect(),
        _ => Vec::new(),
    };

    let upload_prefix = format!("{prefix}{upload_file_type}.files.");

    for (name, attachment) in uploads {
        let Some(key) = name.strip_prefix(&upload_prefix) else {
            continue;
        };

        match files.iter_mut().find(|(existing, _)| existing == key) {
            Some(file) => file.1 = MediaFile::Upload(attachment.clone()),
            None => files.push((key.to_owned(), MediaFile::Upload(attachment.clone()))),
        }
    }

    media.insert(
        upload_file_type.to_owned(),
        MediaUpload {
            files,
            meta: given["meta"].clone(),
        },
    );

    media
}

/// Port of `Webkul\Product\Repositories\ProductRepository::getCompositeParentIds`: each
/// configurable, grouped and bundle product built from the products, once.
pub async fn composite_parent_ids(product_ids: &[u32]) -> laravel::Result<Vec<u32>> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }

    let configurable_ids: Vec<Option<u32>> = db::table("products")
        .filter(col("id").is_in(product_ids))
        .order_by("id")
        .pluck("parent_id")
        .await?;

    let bundle_ids = db::table("product_bundle_options")
        .join(
            "product_bundle_option_products",
            col("product_bundle_option_products.product_bundle_option_id").eq(col("product_bundle_options.id")),
        )
        .filter(col("product_bundle_option_products.product_id").is_in(product_ids))
        .select(["product_bundle_options.product_id"]);

    let grouped_ids = db::table("product_grouped_products")
        .filter(col("associated_product_id").is_in(product_ids))
        .select(["product_id"]);

    let bundle_and_grouped_ids: Vec<u32> = db::table("products")
        .filter(col("id").is_in(bundle_ids) | col("id").is_in(grouped_ids))
        .order_by("id")
        .pluck("id")
        .await?;

    let mut parent_ids: Vec<u32> = Vec::new();

    for id in configurable_ids.into_iter().flatten().chain(bundle_and_grouped_ids) {
        if !parent_ids.contains(&id) {
            parent_ids.push(id);
        }
    }

    Ok(parent_ids)
}

/// Port of `ProductRepository::searchFromDatabase` for the filters the admin search sends: the
/// category, channel and type, the name (or its synonyms) and a url key, newest first, one page
/// of the toolbar's size.
pub async fn search_from_database(params: &Map<String, Value>) -> laravel::Result<Vec<Product>> {
    let mut params = params.clone();
    params.entry("url_key").or_insert(Value::Null);

    if let Some(query) = params
        .get("query")
        .filter(|query| !super::data::is_empty(query))
        .cloned()
    {
        params.insert("name".to_owned(), query);
    }

    let filled = |key: &str| {
        params
            .get(key)
            .filter(|value| !super::data::is_empty(value))
            .map(display)
    };

    let mut query = db::table("products").select(["products.id"]);

    if let Some(category_ids) = filled("category_id") {
        let category_ids: Vec<String> = category_ids.split(',').map(str::to_owned).collect();

        query = query
            .left_join(
                "product_categories",
                col("product_categories.product_id").eq(col("products.id")),
            )
            .filter(col("product_categories.category_id").is_in(category_ids.as_slice()));
    }

    if let Some(channel_ids) = filled("channel_id") {
        let first = channel_ids.split(',').next().unwrap_or_default().to_owned();

        query = query
            .left_join(
                "product_channels",
                col("products.id").eq(col("product_channels.product_id")),
            )
            .filter(col("product_channels.channel_id").eq(first));
    }

    if let Some(product_type) = filled("type") {
        query = query.filter(col("products.type").eq(product_type.as_str()));

        if product_type == "simple" && filled("exclude_customizable_products").is_some() {
            query = query
                .left_join(
                    "product_customizable_options",
                    col("products.id").eq(col("product_customizable_options.product_id")),
                )
                .filter(col("product_customizable_options.id").is_null());
        }
    }

    let codes: Vec<String> = params.keys().cloned().collect();

    for attribute in find_by_codes(&codes).await? {
        if !matches!(
            attribute.code.as_str(),
            "name" | "status" | "visible_individually" | "url_key"
        ) {
            continue;
        }

        let alias = format!("{}_product_attribute_values", attribute.code);

        query = query
            .left_join(
                format!("product_attribute_values as {alias}").as_str(),
                col("products.id").eq(col(format!("{alias}.product_id"))),
            )
            .filter(col(format!("{alias}.attribute_id")).eq(attribute.id));

        let text_value = format!("{alias}.text_value");

        query = match attribute.code.as_str() {
            "name" => {
                let name = crate::support::php::rawurldecode(&display(&params["name"]));
                let synonyms = crate::marketing::search_synonyms::synonyms_by_query(&name).await?;

                let condition = synonyms
                    .iter()
                    .map(|synonym| col(text_value.as_str()).like(format!("%{synonym}%")))
                    .reduce(|conditions, condition| conditions | condition);

                match condition {
                    Some(condition) => query.filter(condition),
                    None => query,
                }
            }
            "url_key" => match filled("url_key") {
                None => query.filter(col(text_value.as_str()).is_not_null()),
                Some(url_key) => query.filter(
                    col(text_value.as_str()).like(format!("%{}%", crate::support::php::rawurldecode(&url_key))),
                ),
            },
            _ if params[&attribute.code].is_null() => query,
            _ => query.filter(col(format!("{alias}.{}", attribute.column_name())).eq(1)),
        };
    }

    let order = params.get("order").map(display).unwrap_or_else(|| "desc".to_owned());

    query = if order == "asc" {
        query.order_by(col("products.created_at"))
    } else {
        query.order_by(col("products.created_at").desc())
    };

    let limit = super::toolbar::limit(&params).await?;
    let page = core::current()
        .request()
        .query
        .get("page")
        .and_then(to_number)
        .map_or(1, |page| (page as u64).max(1));

    let ids: Vec<u32> = query
        .group_by(["products.id"])
        .limit(u64::from(limit))
        .offset((page - 1) * u64::from(limit))
        .pluck("products.id")
        .await?;

    let mut products = Vec::new();

    for id in ids {
        if let Some(product) = Product::find(id).await? {
            products.push(product);
        }
    }

    Ok(products)
}

/// Port of `ProductRepository::findBySlug` in the storefront search context: the product the
/// external engine finds by its URL key, else the one `findByAttributeCode('url_key', $slug)`
/// finds.
pub async fn find_by_slug(slug: &str) -> laravel::Result<Option<Product>> {
    if crate::product::listing::storefront_driver().await? == crate::product::search::SearchEngine::Elastic
        && let Some(id) = crate::product::search::ElasticSearchEngine.find_by_slug(slug).await?
    {
        return Product::find(id).await;
    }

    find_by_attribute_code("url_key", slug).await
}

/// Port of `ProductRepository::findByAttributeCode`: the product with the value of the
/// attribute, preferring the requested channel and locale, then the default channel's default
/// locale, as the attribute is kept per channel and per locale.
pub async fn find_by_attribute_code(code: &str, value: &str) -> laravel::Result<Option<Product>> {
    use crate::models::attribute::Attribute;
    use crate::models::product::ProductAttributeValue;

    let Some(attribute) = Attribute::query().filter(Attribute::code.eq(code)).first().await? else {
        return Err(laravel::Error::msg(format!(
            "Attempt to read property \"id\" on null (no attribute `{code}`)"
        )));
    };

    let values = ProductAttributeValue::query()
        .filter(ProductAttributeValue::attribute_id.eq(attribute.id))
        .filter(col(attribute.column_name()).eq(value))
        .order_by(ProductAttributeValue::id)
        .get()
        .await?;

    let core = core::load().await?;
    let channel = core.requested_channel_code();
    let locale = core.requested_locale_code();
    let default_locale = core
        .default_channel()
        .and_then(|channel| core.channel_default_locale(channel))
        .map(|locale| locale.code.clone());

    let all: Vec<&ProductAttributeValue> = values.iter().collect();

    let filtered = match (attribute.value_per_channel, attribute.value_per_locale) {
        (true, true) => {
            let channel_values: Vec<_> = all.iter().copied().filter(|value| value.channel == channel).collect();
            let preferred = by_locale(&channel_values, &locale, default_locale.as_deref());

            if preferred.is_empty() { all } else { preferred }
        }
        (true, false) => all.iter().copied().filter(|value| value.channel == channel).collect(),
        (false, true) => {
            let preferred = by_locale(&all, &locale, default_locale.as_deref());

            if preferred.is_empty() { all } else { preferred }
        }
        (false, false) => all,
    };

    match filtered.first() {
        Some(value) => Product::find(value.product_id).await,
        None => Ok(None),
    }
}

/// The values in the locale, else in the default locale, else none.
fn by_locale<'a>(
    values: &[&'a crate::models::product::ProductAttributeValue],
    locale: &str,
    default_locale: Option<&str>,
) -> Vec<&'a crate::models::product::ProductAttributeValue> {
    let in_locale = |locale: Option<&str>| -> Vec<&'a crate::models::product::ProductAttributeValue> {
        values
            .iter()
            .copied()
            .filter(|value| locale.is_some() && value.locale.as_deref() == locale)
            .collect()
    };

    let requested = in_locale(Some(locale));
    if !requested.is_empty() {
        return requested;
    }

    in_locale(default_locale)
}
