//! Port of `packages/Webkul/Product/src/Repositories/ProductCustomizableOptionRepository.php` and
//! `ProductCustomizableOptionPriceRepository.php`.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value};

use super::data::sql_value;
use crate::models::product::{Product, ProductCustomizableOption, ProductCustomizableOptionPrice};
use crate::support::core;

/// `ProductCustomizableOption::$fillable`.
const OPTION_FILLABLE: [&str; 5] = [
    "is_required",
    "max_characters",
    "sort_order",
    "supported_file_extensions",
    "type",
];

/// `ProductCustomizableOptionPrice::$fillable`, the columns the table has.
const PRICE_FILLABLE: [&str; 3] = ["label", "price", "sort_order"];

/// Port of `ProductCustomizableOptionRepository::saveCustomizableOptions`: updates the product's
/// options sent by id, creates the `option_*` ones, deletes the rest, and saves each option's
/// prices the same way, never touching another product's options or prices.
pub async fn save_customizable_options(data: Value, product: &Product) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(product.id))
        .order_by(ProductCustomizableOption::id)
        .get()
        .await?
        .into_iter()
        .map(|option| option.id)
        .collect();

    if let Some(options) = data.get("customizable_options").and_then(Value::as_object) {
        for (key, inputs) in options {
            let option_id = match position_of(&previous_ids, key) {
                None => db::table("product_customizable_options")
                    .insert_get_id(fill(inputs, &OPTION_FILLABLE).set("product_id", product.id), "id")
                    .await
                    .map(|id| u32::try_from(id).unwrap_or_default())?,
                Some(index) => {
                    let option_id = previous_ids.remove(index);
                    if fills_any(inputs, &OPTION_FILLABLE) {
                        db::table("product_customizable_options")
                            .filter(col("id").eq(option_id))
                            .update(fill(inputs, &OPTION_FILLABLE))
                            .await?;
                    }

                    option_id
                }
            };

            save_translations(option_id, inputs).await?;
            save_customizable_option_prices(inputs, option_id).await?;
        }
    }

    for option_id in previous_ids {
        db::table("product_customizable_options")
            .filter(col("id").eq(option_id))
            .delete()
            .await?;
    }

    Ok(())
}

/// Port of `ProductCustomizableOptionPriceRepository::saveCustomizableOptionPrices`.
async fn save_customizable_option_prices(data: &Value, option_id: u32) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = ProductCustomizableOptionPrice::query()
        .filter(ProductCustomizableOptionPrice::product_customizable_option_id.eq(option_id))
        .order_by(ProductCustomizableOptionPrice::id)
        .get()
        .await?
        .into_iter()
        .map(|price| price.id)
        .collect();

    if let Some(prices) = data.get("prices").and_then(Value::as_object) {
        for (key, inputs) in prices {
            match position_of(&previous_ids, key) {
                None => {
                    db::table("product_customizable_option_prices")
                        .insert(fill(inputs, &PRICE_FILLABLE).set("product_customizable_option_id", option_id))
                        .await?;
                }
                Some(index) => {
                    let price_id = previous_ids.remove(index);
                    if fills_any(inputs, &PRICE_FILLABLE) {
                        db::table("product_customizable_option_prices")
                            .filter(col("id").eq(price_id))
                            .update(fill(inputs, &PRICE_FILLABLE))
                            .await?;
                    }
                }
            }
        }
    }

    for price_id in previous_ids {
        db::table("product_customizable_option_prices")
            .filter(col("id").eq(price_id))
            .delete()
            .await?;
    }

    Ok(())
}

/// Astrotomic's `fill` of the translated `label`: the label under each locale key, or at the top
/// level for the current locale.
async fn save_translations(option_id: u32, inputs: &Value) -> laravel::Result<()> {
    let Some(inputs) = inputs.as_object() else {
        return Ok(());
    };

    let core = core::load().await?;
    let mut labels: Vec<(String, Value)> = Vec::new();

    if let Some(label) = inputs.get("label") {
        labels.push((crate::support::translator::locale(), label.clone()));
    }

    for (key, value) in inputs {
        if core.locale_by_code(key).is_some()
            && let Some(label) = value.as_object().and_then(|translation| translation.get("label"))
        {
            labels.push((key.clone(), label.clone()));
        }
    }

    for (locale, label) in labels {
        let existing: Option<u32> = db::table("product_customizable_option_translations")
            .filter(col("product_customizable_option_id").eq(option_id))
            .filter(col("locale").eq(&locale))
            .value("id")
            .await?;

        match existing {
            Some(id) => {
                db::table("product_customizable_option_translations")
                    .filter(col("id").eq(id))
                    .update(Values::new().set("label", sql_value(&label)))
                    .await?;
            }
            None => {
                db::table("product_customizable_option_translations")
                    .insert(
                        Values::new()
                            .set("product_customizable_option_id", option_id)
                            .set("locale", locale)
                            .set("label", sql_value(&label)),
                    )
                    .await?;
            }
        }
    }

    Ok(())
}

/// `$previousIds->search($key)`: where the key sent names one of the previous ids, by PHP's loose
/// comparison of a string key with an integer id.
pub(super) fn position_of(previous_ids: &[u32], key: &str) -> Option<usize> {
    let id: u32 = key.trim().parse().ok()?;

    previous_ids.iter().position(|previous_id| *previous_id == id)
}

/// The fillable attributes of the inputs.
pub(super) fn fill(inputs: &Value, fillable: &[&str]) -> Values {
    let empty = Map::new();
    let inputs = inputs.as_object().unwrap_or(&empty);

    fillable
        .iter()
        .filter_map(|column| inputs.get(*column).map(|value| (*column, value)))
        .fold(Values::new(), |values, (column, value)| match (column, value) {
            // A boolean column, which PostgreSQL fills only with a boolean.
            ("is_required", Value::Number(number)) => values.set(column, number.as_f64() != Some(0.0)),
            ("is_required", Value::String(text)) => values.set(column, !matches!(text.as_str(), "" | "0")),
            _ => values.set(column, sql_value(value)),
        })
}

/// Whether the inputs set any fillable attribute, so there is something to update.
pub(super) fn fills_any(inputs: &Value, fillable: &[&str]) -> bool {
    fillable.iter().any(|column| inputs.get(*column).is_some())
}
