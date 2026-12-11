//! What `admin::catalog.products.edit` and its partials read of the product: the PHP views reach
//! these through the model's relations and the repositories they resolve, so the handler loads
//! them up front.

use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

use super::products::is_customizable;
use crate::attribute::attributes::family_attributes;
use crate::data_grid::GridRow;
use crate::models::attribute::Attribute;
use crate::models::booking_product::{
    BookingProduct, BookingProductAppointmentSlot, BookingProductDefaultSlot, BookingProductEventTicket,
    BookingProductRentalSlot, BookingProductTableSlot,
};
use crate::models::product::{Product, ProductAttributeValue};
use crate::product::configurable::super_attributes_of;
use crate::product::data::attribute_value_for;
use crate::product::{product_video, types};
use crate::support::core::{Core, media_file_name};
use crate::support::{core, php, routes, storage, translator};

type Row = Map<String, Value>;

fn object(value: Value) -> Row {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn rows(rows: Vec<GridRow>) -> Vec<Row> {
    rows.into_iter().map(|GridRow(row)| row).collect()
}

fn values(rows: Vec<Row>) -> Value {
    Value::Array(rows.into_iter().map(Value::Object).collect())
}

/// The id of a row as a number.
fn id_of(row: &Row) -> u64 {
    row.get("id").and_then(Value::as_u64).unwrap_or_default()
}

/// Astrotomic's translated attribute: the app locale's translation, else the fallback locale's.
async fn translated(table: &str, foreign_key: &str, id: u64, column: &str) -> laravel::Result<Value> {
    let locale = translator::locale();
    let fallback = translator::fallback_locale();

    for locale in [locale, fallback] {
        let value: Option<Option<String>> = db::table(table)
            .filter(col(foreign_key).eq(id))
            .filter(col("locale").eq(locale.as_str()))
            .value(column)
            .await?;

        if let Some(value) = value {
            return Ok(json!(value));
        }
    }

    Ok(Value::Null)
}

/// The translation of the requested locale, as the downloadable models' `toArray` reads it.
async fn requested_translation(table: &str, foreign_key: &str, id: u64, column: &str) -> laravel::Result<Value> {
    let locale = core::load().await?.requested_locale_code();

    let value: Option<Option<String>> = db::table(table)
        .filter(col(foreign_key).eq(id))
        .filter(col("locale").eq(locale.as_str()))
        .value(column)
        .await?;

    Ok(json!(value.flatten().unwrap_or_default()))
}

/// `Product::toArray()`: its columns and the value of each family attribute in the requested
/// channel and locale.
async fn product_array(product: &Product, core: &Core) -> laravel::Result<Row> {
    let mut data = object(serde_json::to_value(product)?);

    let values = ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .order_by(ProductAttributeValue::id)
        .get()
        .await?;

    let channel = core.requested_channel_code();
    let locale = core.requested_locale_code_in_requested_channel();

    for attribute in family_attributes(product.attribute_family_id).await? {
        // `Product::getAttribute` reads a column the product has set (`sku`) before the value.
        if data.get(&attribute.code).is_some_and(|column| !column.is_null()) {
            continue;
        }

        data.insert(
            attribute.code.clone(),
            attribute_value_for(&values, &attribute, channel.as_deref(), Some(&locale), core),
        );
    }

    Ok(data)
}

/// `$product->images`, each with its `url`, `file_name` and translated `alt_text`.
async fn images(product_id: u32) -> laravel::Result<Value> {
    let mut images = rows(
        db::table("product_images")
            .filter(col("product_id").eq(product_id))
            .order_by("position")
            .get::<GridRow>()
            .await?,
    );

    for image in &mut images {
        let path = image.get("path").and_then(Value::as_str).unwrap_or_default().to_owned();
        let alt_text = translated(
            "product_image_translations",
            "product_image_id",
            id_of(image),
            "alt_text",
        )
        .await?;

        image.insert("alt_text".to_owned(), alt_text);
        let image_id = u32::try_from(id_of(image)).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let preview = crate::product::media_variants::admin_preview_url(image_id, &path).await?;
        image.insert("preview_url".to_owned(), preview.into());
        image.insert("url".to_owned(), json!(storage::url(&path)));
        image.insert("file_name".to_owned(), json!(media_file_name::file_name(&path)));
    }

    Ok(values(images))
}

/// `$product->videos`, each with its `url` and `file_name`.
async fn videos(product_id: u32) -> laravel::Result<Value> {
    let mut videos = rows(
        db::table("product_videos")
            .filter(col("product_id").eq(product_id))
            .order_by("position")
            .get::<GridRow>()
            .await?,
    );

    for video in &mut videos {
        let path = video.get("path").and_then(Value::as_str).unwrap_or_default().to_owned();

        video.insert("url".to_owned(), json!(storage::url(&path)));
        video.insert("file_name".to_owned(), json!(media_file_name::file_name(&path)));
    }

    Ok(values(videos))
}

/// The rows of `table` whose `column` is `id`, by id.
async fn rows_of(table: &str, column: &str, id: u32) -> laravel::Result<Vec<Row>> {
    Ok(rows(
        db::table(table)
            .filter(col(column).eq(id))
            .order_by("id")
            .get::<GridRow>()
            .await?,
    ))
}

/// A product as the edit page's lists show it: `toArray()` with the relations named loaded.
async fn related_product(
    product: &Product,
    core: &Core,
    with_inventory_indices: bool,
    with_inventories: bool,
) -> laravel::Result<Value> {
    let mut data = product_array(product, core).await?;

    data.insert("images".to_owned(), images(product.id).await?);

    if with_inventory_indices {
        data.insert(
            "inventory_indices".to_owned(),
            values(rows_of("product_inventory_indices", "product_id", product.id).await?),
        );
    }

    if with_inventories {
        data.insert(
            "inventories".to_owned(),
            values(rows_of("product_inventories", "product_id", product.id).await?),
        );
    }

    Ok(Value::Object(data))
}

/// The products linked to the product through the pivot `table` (`up_sells`, `cross_sells`,
/// `related_products`), with their images.
async fn linked_products(table: &str, product_id: u32, core: &Core) -> laravel::Result<Value> {
    let child_ids: Vec<u32> = db::table(table)
        .filter(col("parent_id").eq(product_id))
        .pluck("child_id")
        .await?;

    let mut products = Vec::new();
    for child_id in child_ids {
        if let Some(child) = Product::find(child_id).await? {
            products.push(related_product(&child, core, false, false).await?);
        }
    }

    Ok(Value::Array(products))
}

/// `$product->grouped_products` by sort order, with each associated product's inventory indices
/// and images.
async fn grouped_products(product_id: u32, core: &Core) -> laravel::Result<Value> {
    let mut grouped = rows(
        db::table("product_grouped_products")
            .filter(col("product_id").eq(product_id))
            .order_by("sort_order")
            .get::<GridRow>()
            .await?,
    );

    for row in &mut grouped {
        let associated_id = row
            .get("associated_product_id")
            .and_then(Value::as_u64)
            .unwrap_or_default();

        let associated = match Product::find(u32::try_from(associated_id).unwrap_or_default()).await? {
            Some(associated) => related_product(&associated, core, true, false).await?,
            None => Value::Null,
        };
        row.insert("associated_product".to_owned(), associated);
    }

    Ok(values(grouped))
}

/// `$product->bundle_options` with their products, each product with its inventory indices and
/// images.
async fn bundle_options(product: &Product, core: &Core) -> laravel::Result<Value> {
    let product_json = serde_json::to_value(product)?;
    let mut options = rows_of("product_bundle_options", "product_id", product.id).await?;

    for option in &mut options {
        let option_id = id_of(option);

        option.insert(
            "label".to_owned(),
            translated(
                "product_bundle_option_translations",
                "product_bundle_option_id",
                option_id,
                "label",
            )
            .await?,
        );
        option.insert("product".to_owned(), product_json.clone());

        let mut option_products = rows(
            db::table("product_bundle_option_products")
                .filter(col("product_bundle_option_id").eq(option_id))
                .order_by("id")
                .get::<GridRow>()
                .await?,
        );

        for option_product in &mut option_products {
            let product_id = option_product
                .get("product_id")
                .and_then(Value::as_u64)
                .unwrap_or_default();

            let bundled = match Product::find(u32::try_from(product_id).unwrap_or_default()).await? {
                Some(bundled) => related_product(&bundled, core, true, false).await?,
                None => Value::Null,
            };
            option_product.insert("product".to_owned(), bundled);
        }

        option.insert("bundle_option_products".to_owned(), values(option_products));
    }

    Ok(values(options))
}

/// `$product->customizable_options` by sort order, with their prices.
async fn customizable_options(product: &Product) -> laravel::Result<Value> {
    let product_json = serde_json::to_value(product)?;
    let mut options = rows(
        db::table("product_customizable_options")
            .filter(col("product_id").eq(product.id))
            .order_by("sort_order")
            .get::<GridRow>()
            .await?,
    );

    for option in &mut options {
        let option_id = id_of(option);

        option.insert(
            "label".to_owned(),
            translated(
                "product_customizable_option_translations",
                "product_customizable_option_id",
                option_id,
                "label",
            )
            .await?,
        );
        option.insert("product".to_owned(), product_json.clone());
        option.insert(
            "customizable_option_prices".to_owned(),
            values(rows(
                db::table("product_customizable_option_prices")
                    .filter(col("product_customizable_option_id").eq(option_id))
                    .order_by("id")
                    .get::<GridRow>()
                    .await?,
            )),
        );
    }

    Ok(values(options))
}

/// `$product->downloadable_links` (or `_samples`) by sort order, as their `toArray` gives them.
async fn downloadables(product_id: u32, links: bool) -> laravel::Result<Value> {
    let (table, translations, foreign_key) = if links {
        (
            "product_downloadable_links",
            "product_downloadable_link_translations",
            "product_downloadable_link_id",
        )
    } else {
        (
            "product_downloadable_samples",
            "product_downloadable_sample_translations",
            "product_downloadable_sample_id",
        )
    };

    let mut downloadables = rows(
        db::table(table)
            .filter(col("product_id").eq(product_id))
            .order_by("sort_order")
            .get::<GridRow>()
            .await?,
    );

    for downloadable in &mut downloadables {
        let id = id_of(downloadable);
        let has = |key: &str| {
            downloadable
                .get(key)
                .is_some_and(|value| !crate::product::data::is_empty(value))
        };

        let file_url = if !has("file") {
            Value::Null
        } else if links {
            json!(routes::url(
                "admin.catalog.products.downloadable.link_file",
                vec![id.into(), "file".into()]
            )?)
        } else {
            json!(routes::url(
                "admin.catalog.products.downloadable.sample_file",
                vec![id.into()]
            )?)
        };

        let sample_file_url = (links && has("sample_file"))
            .then(|| {
                routes::url(
                    "admin.catalog.products.downloadable.link_file",
                    vec![id.into(), "sample_file".into()],
                )
            })
            .transpose()?;

        downloadable.insert(
            "title".to_owned(),
            requested_translation(translations, foreign_key, id, "title").await?,
        );
        downloadable.insert("file_url".to_owned(), file_url);

        if links {
            downloadable.insert("sample_file_url".to_owned(), json!(sample_file_url));
        }
    }

    Ok(values(downloadables))
}

/// `$product->variants` with their attribute family, images and inventories.
async fn variants(product_id: u32, core: &Core) -> laravel::Result<Value> {
    let variants = Product::query()
        .filter(Product::parent_id.eq(product_id))
        .order_by(Product::id)
        .get()
        .await?;

    let mut families: HashMap<u32, Value> = HashMap::new();
    let mut data = Vec::with_capacity(variants.len());

    for variant in &variants {
        let mut variant_data = match related_product(variant, core, false, true).await? {
            Value::Object(map) => map,
            _ => Map::new(),
        };

        let family = match variant.attribute_family_id {
            Some(family_id) => match families.get(&family_id) {
                Some(family) => family.clone(),
                None => {
                    let family = db::table("attribute_families")
                        .filter(col("id").eq(family_id))
                        .first::<GridRow>()
                        .await?
                        .map_or(Value::Null, |GridRow(row)| Value::Object(row));
                    families.insert(family_id, family.clone());
                    family
                }
            },
            None => Value::Null,
        };
        variant_data.insert("attribute_family".to_owned(), family);

        data.push(Value::Object(variant_data));
    }

    Ok(Value::Array(data))
}

/// `$product->super_attributes` with their options, each option with its attribute and
/// translations.
async fn super_attributes(product: &Product) -> laravel::Result<Value> {
    let mut data = Vec::new();

    for attribute in super_attributes_of(product).await? {
        let attribute_json = serde_json::to_value(&attribute)?;

        let mut options = rows(
            db::table("attribute_options")
                .filter(col("attribute_id").eq(attribute.id))
                .order_by("sort_order")
                .get::<GridRow>()
                .await?,
        );

        for option in &mut options {
            let option_id = id_of(option);

            option.insert(
                "label".to_owned(),
                translated(
                    "attribute_option_translations",
                    "attribute_option_id",
                    option_id,
                    "label",
                )
                .await?,
            );
            option.insert("attribute".to_owned(), attribute_json.clone());
            option.insert(
                "translations".to_owned(),
                values(rows(
                    db::table("attribute_option_translations")
                        .filter(col("attribute_option_id").eq(option_id))
                        .order_by("id")
                        .get::<GridRow>()
                        .await?,
                )),
            );
        }

        let mut attribute_data = object(attribute_json);
        attribute_data.insert("options".to_owned(), values(options));
        data.push(Value::Object(attribute_data));
    }

    Ok(Value::Array(data))
}

/// `$attribute->validations` with the `required: true` rule removed, as the media controls ask
/// of an attribute that already has a file.
fn without_required(validations: &str) -> String {
    let pattern = regex::Regex::new(r"required:\s*true\s*,?\s*").expect("the pattern is valid");

    pattern.replace_all(validations, "").into_owned()
}

/// The `{id, label}` options a `select` or `multiselect` attribute offers: the tax categories,
/// the active RMA rules (and the product's own if it was deactivated since), or the attribute's
/// options by sort order.
async fn select_options(attribute: &Attribute, selected: &Value) -> laravel::Result<Value> {
    let option = |id: Value, label: Value| json!({ "id": php_string(&id), "label": label });

    let options: Vec<Value> = if attribute.r#type == "select" && attribute.code == "tax_category_id" {
        rows(db::table("tax_categories").order_by("id").get::<GridRow>().await?)
            .into_iter()
            .map(|row| option(row["id"].clone(), row.get("name").cloned().unwrap_or(Value::Null)))
            .collect()
    } else if attribute.r#type == "select" && attribute.code == "rma_rule_id" {
        let mut rules = rows(
            db::table("rma_rules")
                .filter(col("status").eq(true))
                .order_by("id")
                .get::<GridRow>()
                .await?,
        );

        let selected_id = php_string(selected);
        let missing = crate::support::core::config::is_truthy(selected)
            && !rules.iter().any(|rule| php_string(&rule["id"]) == selected_id);

        if missing
            && let Some(GridRow(rule)) = db::table("rma_rules")
                .filter(col("id").eq(selected_id.as_str()))
                .first::<GridRow>()
                .await?
        {
            rules.push(rule);
        }

        rules
            .into_iter()
            .map(|row| option(row["id"].clone(), row.get("name").cloned().unwrap_or(Value::Null)))
            .collect()
    } else {
        rows(
            db::table("attribute_options")
                .filter(col("attribute_id").eq(attribute.id))
                .order_by("sort_order")
                .get::<GridRow>()
                .await?,
        )
        .into_iter()
        .map(|row| option(row["id"].clone(), row.get("admin_name").cloned().unwrap_or(Value::Null)))
        .collect()
    };

    Ok(Value::Array(options))
}

/// `(string) $value`.
fn php_string(value: &Value) -> String {
    crate::support::core::config::display(value)
}

/// A group's editable attribute as the controls read it.
async fn attribute_data(attribute: &Attribute, product: &Row) -> laravel::Result<Value> {
    let validations = attribute.validations();
    let value = product.get(&attribute.code).cloned().unwrap_or(Value::Null);

    let mut data = object(serde_json::to_value(attribute)?);

    let admin_name: Option<Option<String>> = db::table("attribute_translations")
        .filter(col("attribute_id").eq(attribute.id))
        .filter(col("locale").eq(translator::locale().as_str()))
        .value("name")
        .await?;
    data.insert("admin_name".to_owned(), json!(admin_name.flatten()));

    data.insert("validations".to_owned(), json!(validations));
    data.insert(
        "validations_without_required".to_owned(),
        json!(without_required(&validations)),
    );

    if matches!(attribute.r#type.as_str(), "select" | "multiselect") {
        data.insert("select_options".to_owned(), select_options(attribute, &value).await?);
    }

    if attribute.r#type == "checkbox" {
        let options: Vec<Value> = rows(
            db::table("attribute_options")
                .filter(col("attribute_id").eq(attribute.id))
                .order_by("id")
                .get::<GridRow>()
                .await?,
        )
        .into_iter()
        .map(|row| json!({ "id": php_string(&row["id"]), "admin_name": row.get("admin_name") }))
        .collect();
        data.insert("options".to_owned(), Value::Array(options));
    }

    if matches!(attribute.r#type.as_str(), "image" | "file") {
        let stored = php_string(&value);
        let source = if !stored.is_empty() && laravel::storage::exists(&stored).await? {
            storage::url(&stored)
        } else {
            String::new()
        };
        data.insert("media_source".to_owned(), json!(source));
    }

    Ok(Value::Object(data))
}

/// `$product->attribute_family->attribute_groups->groupBy('column')`, each group with
/// `getEditableAttributes($group)`: its attributes by position, but the super attributes and those
/// the product's type skips.
async fn column_groups(product: &Product, product_data: &Row) -> laravel::Result<Value> {
    let Some(family_id) = product.attribute_family_id else {
        return Ok(json!({}));
    };

    let mut skipped: Vec<String> = super_attributes_of(product)
        .await?
        .into_iter()
        .map(|attribute| attribute.code)
        .collect();
    skipped.extend(
        types::skip_attributes(&product.r#type)
            .iter()
            .map(|code| (*code).to_owned()),
    );

    let groups = rows(
        db::table("attribute_groups")
            .filter(col("attribute_family_id").eq(family_id))
            .order_by("column")
            .order_by("position")
            .get::<GridRow>()
            .await?,
    );

    let mut by_column = Map::new();

    for mut group in groups {
        let attribute_ids: Vec<u32> = db::table("attribute_group_mappings")
            .filter(col("attribute_group_id").eq(id_of(&group)))
            .order_by("position")
            .pluck("attribute_id")
            .await?;

        let mut attributes = Vec::new();
        for attribute_id in attribute_ids {
            let Some(attribute) = Attribute::find(attribute_id).await? else {
                continue;
            };

            if skipped.contains(&attribute.code) {
                continue;
            }

            attributes.push(attribute_data(&attribute, product_data).await?);
        }
        group.insert("editable_attributes".to_owned(), Value::Array(attributes));

        let column = php_string(group.get("column").unwrap_or(&Value::Null));
        if let Value::Array(groups) = by_column.entry(column).or_insert_with(|| json!([])) {
            groups.push(Value::Object(group));
        }
    }

    Ok(Value::Object(by_column))
}

/// `$product` as the edit page reads it.
async fn product_data(product: &Product, core: &Core) -> laravel::Result<Value> {
    let mut data = product_array(product, core).await?;

    data.insert("is_composite".to_owned(), json!(types::is_composite(&product.r#type)));
    data.insert(
        "is_customizable".to_owned(),
        json!(matches!(product.r#type.as_str(), "simple" | "virtual") && is_customizable(product).await?),
    );
    data.insert("additional_views".to_owned(), json!([]));

    data.insert("images".to_owned(), images(product.id).await?);
    data.insert("videos".to_owned(), videos(product.id).await?);

    let channel_ids: Vec<u32> = db::table("product_channels")
        .filter(col("product_id").eq(product.id))
        .pluck("channel_id")
        .await?;
    data.insert(
        "channels".to_owned(),
        Value::Array(channel_ids.into_iter().map(|id| json!({ "id": id })).collect()),
    );

    let category_ids: Vec<u32> = db::table("product_categories")
        .filter(col("product_id").eq(product.id))
        .pluck("category_id")
        .await?;
    data.insert(
        "categories".to_owned(),
        Value::Array(category_ids.into_iter().map(|id| json!({ "id": id })).collect()),
    );

    data.insert(
        "inventories".to_owned(),
        values(rows_of("product_inventories", "product_id", product.id).await?),
    );
    data.insert(
        "ordered_inventories".to_owned(),
        values(rows_of("product_ordered_inventories", "product_id", product.id).await?),
    );
    data.insert(
        "customer_group_prices".to_owned(),
        values(rows_of("product_customer_group_prices", "product_id", product.id).await?),
    );

    data.insert(
        "up_sells".to_owned(),
        linked_products("product_up_sells", product.id, core).await?,
    );
    data.insert(
        "cross_sells".to_owned(),
        linked_products("product_cross_sells", product.id, core).await?,
    );
    data.insert(
        "related_products".to_owned(),
        linked_products("product_relations", product.id, core).await?,
    );

    data.insert("grouped_products".to_owned(), grouped_products(product.id, core).await?);
    data.insert("bundle_options".to_owned(), bundle_options(product, core).await?);
    data.insert("customizable_options".to_owned(), customizable_options(product).await?);
    data.insert("downloadable_links".to_owned(), downloadables(product.id, true).await?);
    data.insert(
        "downloadable_samples".to_owned(),
        downloadables(product.id, false).await?,
    );
    data.insert("variants".to_owned(), variants(product.id, core).await?);
    data.insert("super_attributes".to_owned(), super_attributes(product).await?);

    Ok(Value::Object(data))
}

/// `$timestamp->format('Y-m-d H:i:s')` in the application timezone.
fn formatted(timestamp: Option<laravel::time::Timestamp>) -> Value {
    timestamp
        .and_then(|timestamp| crate::booking_product::local(timestamp).ok())
        .map_or(Value::Null, |date| json!(php::date("Y-m-d H:i:s", &date)))
}

/// `BookingProductRepository::findOneByField('product_id', $product->id)` with the slots and
/// tickets the booking partials read.
async fn booking_product(product_id: u32) -> laravel::Result<Value> {
    let Some(booking) = BookingProduct::query()
        .filter(BookingProduct::product_id.eq(product_id))
        .first()
        .await?
    else {
        return Ok(Value::Null);
    };

    let mut data = object(serde_json::to_value(&booking)?);

    data.insert("available_from_formatted".to_owned(), formatted(booking.available_from));
    data.insert("available_to_formatted".to_owned(), formatted(booking.available_to));

    data.insert(
        "default_slot".to_owned(),
        serde_json::to_value(
            BookingProductDefaultSlot::query()
                .filter(BookingProductDefaultSlot::booking_product_id.eq(booking.id))
                .first()
                .await?,
        )?,
    );
    data.insert(
        "appointment_slot".to_owned(),
        serde_json::to_value(
            BookingProductAppointmentSlot::query()
                .filter(BookingProductAppointmentSlot::booking_product_id.eq(booking.id))
                .first()
                .await?,
        )?,
    );
    data.insert(
        "rental_slot".to_owned(),
        serde_json::to_value(
            BookingProductRentalSlot::query()
                .filter(BookingProductRentalSlot::booking_product_id.eq(booking.id))
                .first()
                .await?,
        )?,
    );
    data.insert(
        "table_slot".to_owned(),
        serde_json::to_value(
            BookingProductTableSlot::query()
                .filter(BookingProductTableSlot::booking_product_id.eq(booking.id))
                .first()
                .await?,
        )?,
    );

    let mut tickets = Vec::new();
    for ticket in BookingProductEventTicket::query()
        .filter(BookingProductEventTicket::booking_product_id.eq(booking.id))
        .order_by(BookingProductEventTicket::id)
        .get()
        .await?
    {
        let mut ticket_data = object(serde_json::to_value(&ticket)?);

        for column in ["name", "description"] {
            ticket_data.insert(
                column.to_owned(),
                translated(
                    "booking_product_event_ticket_translations",
                    "booking_product_event_ticket_id",
                    ticket.id,
                    column,
                )
                .await?,
            );
        }

        tickets.push(Value::Object(ticket_data));
    }
    data.insert("event_tickets".to_owned(), Value::Array(tickets));

    Ok(Value::Object(data))
}

/// The categories under the requested channel's root, as
/// `CategoryRepository::getVisibleCategoryIds($rootId)` lists them.
async fn visible_category_ids(root_id: Option<u32>) -> laravel::Result<Vec<u32>> {
    let mut query = db::table("categories").filter(col("status").eq(true));

    if let Some(root_id) = root_id
        && let Some((left, right)) = db::table("categories")
            .filter(col("id").eq(root_id))
            .select(["_lft", "_rgt"])
            .first::<(u32, u32)>()
            .await?
    {
        query = query.filter(col("_lft").ge(left)).filter(col("_lft").le(right));
    }

    query.pluck("id").await
}

/// The view data of `admin::catalog.products.edit`.
pub async fn view_data(product: &Product) -> laravel::Result<Value> {
    let core = core::load().await?;

    let data = product_data(product, &core).await?;
    let column_groups = column_groups(product, &object(data.clone())).await?;

    let locale_code = core.requested_locale_code_in_requested_channel();
    let edit_locale = serde_json::to_value(core.locale_by_code(&locale_code))?;

    let visible = visible_category_ids(core.requested_channel().and_then(|channel| channel.root_category_id)).await?;
    let preserved: Vec<Value> = data["categories"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|category| category["id"].as_u64())
        .filter(|id| !visible.iter().any(|visible| u64::from(*visible) == *id))
        .map(|id| json!(id))
        .collect();

    let yesterday = php::now().checked_sub(1.days()).unwrap_or_else(|_| php::now());

    Ok(json!({
        "product": data,
        "columnGroups": column_groups,
        "editLocale": edit_locale,
        "activeInventorySources": values(rows(
            db::table("inventory_sources")
                .filter(col("status").eq(true))
                .order_by("id")
                .get::<GridRow>()
                .await?,
        )),
        "customerGroups": values(rows(
            db::table("customer_groups").order_by("id").get::<GridRow>().await?,
        )),
        "preservedCategoryIds": preserved,
        "bookingProduct": booking_product(product.id).await?,
        "bookingDateMin": format!("{} 23:59:59", php::date("Y-m-d", &yesterday)),
        "productVideoMaxSize": product_video::max_upload_size(),
        "productVideoAcceptedTypes": product_video::allowed_extensions().join(","),
    }))
}
