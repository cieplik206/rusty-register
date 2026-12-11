//! Port of `packages/Webkul/Product/src/Repositories/ProductBundleOptionRepository.php` and
//! `ProductBundleOptionProductRepository.php`.

use laravel::db::{self, col};
use serde_json::{Value, json};

use super::customizable_options::{fill, fills_any, position_of};
use super::data::{is_empty, sql_value};
use super::translations::save_translations;
use crate::models::product::Product;

/// `ProductBundleOption::$fillable`, besides the product.
const OPTION_FILLABLE: [&str; 3] = ["type", "is_required", "sort_order"];

/// `ProductBundleOptionProduct::$fillable`, besides the option.
const OPTION_PRODUCT_FILLABLE: [&str; 5] = ["qty", "is_user_defined", "sort_order", "is_default", "product_id"];

/// Port of `ProductBundleOptionRepository::saveBundleOptions`: creates the `option_*` options,
/// updates the ones sent by id, saves each option's products, and deletes the options left out.
pub async fn save_bundle_options(data: &Value, product: &Product) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = db::table("product_bundle_options")
        .filter(col("product_id").eq(product.id))
        .order_by("id")
        .pluck("id")
        .await?;

    if let Some(options) = data.get("bundle_options").and_then(Value::as_object) {
        for (key, inputs) in options {
            let option_id = if key.contains("option_") {
                let id = db::table("product_bundle_options")
                    .insert_get_id(fill(inputs, &OPTION_FILLABLE).set("product_id", product.id), "id")
                    .await?;

                u32::try_from(id).unwrap_or_default()
            } else {
                if let Some(index) = position_of(&previous_ids, key) {
                    previous_ids.remove(index);
                }

                let id: u32 = key.trim().parse().map_err(|_| laravel::abort(404))?;

                if fills_any(inputs, &OPTION_FILLABLE) {
                    db::table("product_bundle_options")
                        .filter(col("id").eq(id))
                        .update(fill(inputs, &OPTION_FILLABLE))
                        .await?;
                }

                id
            };

            save_translations(
                "product_bundle_option_translations",
                "product_bundle_option_id",
                option_id,
                inputs,
                &["label"],
            )
            .await?;

            save_bundle_option_products(inputs.clone(), option_id).await?;
        }
    }

    for id in previous_ids {
        db::table("product_bundle_options")
            .filter(col("id").eq(id))
            .delete()
            .await?;
    }

    Ok(())
}

/// Port of `ProductBundleOptionProductRepository::saveBundleOptionProducts`: updates the option's
/// product the `product_*` entry names (or creates it), updates the ones sent by id, and deletes
/// the rest.
async fn save_bundle_option_products(mut data: Value, option_id: u32) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = db::table("product_bundle_option_products")
        .filter(col("product_bundle_option_id").eq(option_id))
        .order_by("id")
        .pluck("id")
        .await?;

    if data.get("products").is_some() {
        set_is_default_flag(&mut data);

        for (key, inputs) in data["products"].as_object().cloned().unwrap_or_default() {
            let values = fill(&inputs, &OPTION_PRODUCT_FILLABLE).set("product_bundle_option_id", option_id);

            if key.contains("product_") {
                let existing: Option<u32> = db::table("product_bundle_option_products")
                    .filter(col("product_id").eq(sql_value(&inputs["product_id"])))
                    .filter(col("product_bundle_option_id").eq(option_id))
                    .value("id")
                    .await?;

                match existing {
                    Some(id) => {
                        db::table("product_bundle_option_products")
                            .filter(col("id").eq(id))
                            .update(values)
                            .await?;

                        previous_ids.retain(|previous_id| *previous_id != id);
                    }
                    None => {
                        db::table("product_bundle_option_products").insert(values).await?;
                    }
                }
            } else {
                if let Some(index) = position_of(&previous_ids, &key) {
                    previous_ids.remove(index);
                }

                if fills_any(&inputs, &OPTION_PRODUCT_FILLABLE) {
                    db::table("product_bundle_option_products")
                        .filter(col("id").eq(key.trim()))
                        .update(fill(&inputs, &OPTION_PRODUCT_FILLABLE))
                        .await?;
                }
            }
        }
    }

    for id in previous_ids {
        db::table("product_bundle_option_products")
            .filter(col("id").eq(id))
            .delete()
            .await?;
    }

    Ok(())
}

/// Port of `ProductBundleOptionProductRepository::setIsDefaultFlag`: the products not marked
/// default are marked `0`, and a required option with no default gets its first product.
fn set_is_default_flag(data: &mut Value) {
    let is_required = !is_empty(&data["is_required"]);

    let Some(products) = data.get_mut("products").and_then(Value::as_object_mut) else {
        return;
    };

    if products.is_empty() {
        return;
    }

    let mut have_is_default_flag = false;

    for product in products.values_mut() {
        if !is_empty(&product["is_default"]) {
            have_is_default_flag = true;
        } else if let Some(product) = product.as_object_mut() {
            product.insert("is_default".to_owned(), json!(0));
        }
    }

    if !have_is_default_flag
        && is_required
        && let Some(Value::Object(first)) = products.values_mut().next()
    {
        first.insert("is_default".to_owned(), json!(1));
    }
}
