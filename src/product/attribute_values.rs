//! Port of `packages/Webkul/Product/src/Repositories/ProductAttributeValueRepository.php`.

use laravel::db::{self, Values, col};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::Value;

use super::repository::Uploads;
use crate::models::attribute::Attribute;
use crate::models::product::{Product, ProductAttributeValue};
use crate::product::data::{is_empty, sql_value};
use crate::support::core;
use crate::support::core::config::display;
use crate::support::core::sanitizer::{self, Sanitizer};
use crate::support::translator::trans;

/// `array_values($attribute->attributeTypeFields)`: every column an attribute value may fill.
const TYPE_COLUMNS: [&str; 6] = [
    "text_value",
    "float_value",
    "boolean_value",
    "integer_value",
    "datetime_value",
    "date_value",
];

/// Port of `ProductAttributeValueRepository::saveValues`: writes the data's value of each
/// attribute for the data's `channel` and `locale` (else the default channel and its default
/// locale), updating the product's existing value or inserting a new one. An image or file
/// attribute takes the upload named `{prefix}{code}`, stored under the product's directory.
pub async fn save_values(
    data: &Value,
    product: &Product,
    attributes: &[Attribute],
    uploads: &Uploads,
    prefix: &str,
) -> laravel::Result<()> {
    let core = core::load().await?;
    let default_channel = core.default_channel();
    let default_channel_code = default_channel.map(|channel| channel.code.clone());
    let default_locale_code = default_channel
        .and_then(|channel| core.channel_default_locale(channel))
        .map(|locale| locale.code.clone());

    let attribute_values = ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .order_by(ProductAttributeValue::id)
        .get()
        .await?;

    let mut to_insert = Vec::new();

    for attribute in attributes {
        let given = data.get(&attribute.code).filter(|value| !value.is_null());

        let is_media = matches!(attribute.r#type.as_str(), "image" | "file");
        let upload = uploads
            .iter()
            .find(|(name, _)| is_media && name.strip_prefix(prefix) == Some(attribute.code.as_str()))
            .map(|(_, upload)| upload);

        let mut value = match (attribute.r#type.as_str(), upload) {
            (_, Some(upload)) => Value::String(store_upload(upload, product, &attribute.code).await?),
            ("boolean", None) => Value::Bool(given.is_some_and(|value| !is_empty(value))),
            ("multiselect" | "checkbox", None) => Value::String(implode(given)),
            _ => match given {
                Some(value) => value.clone(),
                None => continue,
            },
        };

        if matches!(attribute.r#type.as_str(), "price" | "date" | "select") && is_empty(&value) {
            value = Value::Null;
        }

        let deletes_file = !is_empty(value.get("delete").unwrap_or(&Value::Null));

        if is_media && upload.is_none() && !deletes_file {
            continue;
        }

        let channel = attribute
            .value_per_channel
            .then(|| {
                data["channel"]
                    .as_str()
                    .map(str::to_owned)
                    .or(default_channel_code.clone())
            })
            .flatten();
        let locale = attribute
            .value_per_locale
            .then(|| {
                data["locale"]
                    .as_str()
                    .map(str::to_owned)
                    .or(default_locale_code.clone())
            })
            .flatten();

        let existing = attribute_values.iter().find(|attribute_value| {
            attribute_value.attribute_id == attribute.id
                && (!attribute.value_per_channel || attribute_value.channel == channel)
                && (!attribute.value_per_locale || attribute_value.locale == locale)
        });

        let unique_id = [
            channel.clone().unwrap_or_default(),
            locale.clone().unwrap_or_default(),
            product.id.to_string(),
            attribute.id.to_string(),
        ]
        .into_iter()
        .filter(|part| !part.is_empty() && part != "0")
        .collect::<Vec<_>>()
        .join("|");

        let Some(existing) = existing else {
            let mut values = Values::new();

            for column in TYPE_COLUMNS {
                values = if column == attribute.column_name() {
                    values.set(column, sql_value(&value))
                } else {
                    values.set(column, sql_value(&Value::Null))
                };
            }

            to_insert.push(
                values
                    .set("product_id", product.id)
                    .set("attribute_id", attribute.id)
                    .set("channel", channel)
                    .set("locale", locale)
                    .set("unique_id", unique_id),
            );

            continue;
        };

        if is_media {
            let previous = existing.text_value.as_deref().filter(|previous| !previous.is_empty());

            if deletes_file {
                if let Some(previous) = previous {
                    storage::delete(previous).await?;
                }

                value = Value::Null;
            } else if let Some(previous) = previous
                && value.as_str() != Some(previous)
            {
                storage::delete(previous).await?;
            }
        }

        db::table("product_attribute_values")
            .filter(col("id").eq(existing.id))
            .update(
                Values::new()
                    .set(attribute.column_name(), sql_value(&value))
                    .set("unique_id", unique_id),
            )
            .await?;
    }

    if !to_insert.is_empty() {
        db::table("product_attribute_values").insert(to_insert).await?;
    }

    Ok(())
}

/// `$file->store('products/'.$product->id)`, then `sanitizeSVG`: an SVG that cannot be cleaned is
/// refused on the attribute.
async fn store_upload(upload: &Attachment, product: &Product, code: &str) -> laravel::Result<String> {
    let contents = upload.read(&laravel::config().app.base_path).await?;
    let mime_type = sanitizer::mime_type(&contents);

    let hash = laravel::str::random(40);
    let extension = infer::get(&contents)
        .map(|kind| kind.extension())
        .or_else(|| mime_type.contains("svg").then_some("svg"));
    let path = match extension {
        Some(extension) => format!("products/{}/{hash}.{extension}", product.id),
        None => format!("products/{}/{hash}", product.id),
    };

    storage::put(&path, contents).await?;

    if !Sanitizer::new().sanitize_svg(&path, &mime_type).await? {
        let mut errors = InvalidInput::new();
        errors.add(code, trans("core::app.errors.invalid-svg", &[]));

        return Err(errors.into());
    }

    Ok(path)
}

/// `implode(',', $value ?? [])`.
fn implode(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items.iter().map(display).collect::<Vec<_>>().join(","),
        Some(Value::Object(items)) => items.values().map(display).collect::<Vec<_>>().join(","),
        Some(other) => display(other),
        None => String::new(),
    }
}
