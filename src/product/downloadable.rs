//! Port of `packages/Webkul/Product/src/Repositories/ProductDownloadableLinkRepository.php` and
//! `ProductDownloadableSampleRepository.php`.

use laravel::db::{self, col};
use laravel::http::UploadedFile;
use serde_json::{Value, json};

use super::customizable_options::{fill, fills_any, position_of};
use super::translations::save_translations;
use crate::models::product::Product;

/// `ProductDownloadableLink::$fillable`, besides the product and the translated `title`.
const LINK_FILLABLE: [&str; 11] = [
    "price",
    "url",
    "file",
    "file_name",
    "type",
    "sample_url",
    "sample_file",
    "sample_file_name",
    "sample_type",
    "sort_order",
    "downloads",
];

/// `ProductDownloadableSample::$fillable`, besides the product.
const SAMPLE_FILLABLE: [&str; 5] = ["url", "file", "file_name", "type", "sort_order"];

/// Port of `ProductDownloadableLinkRepository::saveLinks`.
pub async fn save_links(data: &Value, product: &Product) -> laravel::Result<()> {
    save(
        data.get("downloadable_links"),
        product,
        "product_downloadable_links",
        "product_downloadable_link_translations",
        "product_downloadable_link_id",
        "link_",
        &LINK_FILLABLE,
    )
    .await
}

/// Port of `ProductDownloadableSampleRepository::saveSamples`.
pub async fn save_samples(data: &Value, product: &Product) -> laravel::Result<()> {
    save(
        data.get("downloadable_samples"),
        product,
        "product_downloadable_samples",
        "product_downloadable_sample_translations",
        "product_downloadable_sample_id",
        "sample_",
        &SAMPLE_FILLABLE,
    )
    .await
}

/// `saveLinks` and `saveSamples`: creates the entries keyed `{new_prefix}*`, updates the ones sent
/// by id, and deletes the product's entries left out.
async fn save(
    given: Option<&Value>,
    product: &Product,
    table: &str,
    translation_table: &str,
    foreign_key: &str,
    new_prefix: &str,
    fillable: &[&str],
) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = db::table(table)
        .filter(col("product_id").eq(product.id))
        .order_by("id")
        .pluck("id")
        .await?;

    if let Some(entries) = given.and_then(Value::as_object) {
        for (key, inputs) in entries {
            let id = if key.contains(new_prefix) {
                let id = db::table(table)
                    .insert_get_id(
                        fill(inputs, fillable)
                            .set("product_id", product.id)
                            .set("created_at", laravel::now().timestamp())
                            .set("updated_at", laravel::now().timestamp()),
                        "id",
                    )
                    .await?;

                u32::try_from(id).unwrap_or_default()
            } else {
                if let Some(index) = position_of(&previous_ids, key) {
                    previous_ids.remove(index);
                }

                let id: u32 = key.trim().parse().map_err(|_| laravel::abort(404))?;

                if fills_any(inputs, fillable) {
                    db::table(table)
                        .filter(col("id").eq(id))
                        .update(fill(inputs, fillable).set("updated_at", laravel::now().timestamp()))
                        .await?;
                }

                id
            };

            save_translations(translation_table, foreign_key, id, inputs, &["title"]).await?;
        }
    }

    for id in previous_ids {
        db::table(table).filter(col("id").eq(id)).delete().await?;
    }

    Ok(())
}

/// Port of `ProductDownloadableLinkRepository::upload`: the first of the request's `file` and
/// `sample_file` uploads, stored on the private disk, with its client name.
pub async fn upload_link(uploads: &[(&str, &UploadedFile)], product_id: u32) -> laravel::Result<Value> {
    if let Some((r#type, file)) = uploads.first() {
        let path = file
            .store(format!("products/{product_id}/downloadable-links"))
            .disk("private")
            .await?;

        return Ok(json!({
            *r#type: path,
            format!("{type}_name"): file.client_name(),
        }));
    }

    Ok(json!([]))
}

/// Port of `ProductDownloadableSampleRepository::upload`: the request's `file`, stored on the
/// private disk, with its client name.
pub async fn upload_sample(file: Option<&UploadedFile>, product_id: u32) -> laravel::Result<Value> {
    let Some(file) = file else {
        return Ok(json!([]));
    };

    let path = file
        .store(format!("products/{product_id}/downloadable-samples"))
        .disk("private")
        .await?;

    Ok(json!({
        "file": path,
        "file_name": file.client_name(),
    }))
}
