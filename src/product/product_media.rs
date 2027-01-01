//! Port of `Webkul\Product\Repositories\ProductMediaRepository`: the images and videos of a
//! product, uploaded and renamed from the product form.

use std::collections::HashMap;

use laravel::db::{self, Values, col};
use laravel::http::client::Attachment;
use laravel::storage;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::media_variants;
use crate::models::product::Product;
use crate::support::core;
use crate::support::core::config::display;
use crate::support::core::media_file_name;

/// One file of `$data[$type]['files']`: a fresh upload, or the posted `''` that keeps the media
/// the product already has under that id.
#[derive(Clone, Debug)]
pub enum MediaFile {
    Existing,
    Upload(Attachment),
}

/// `$data[$type]` as the product form posts it: the files in their posted order, each under its
/// key (an existing media id, or `image_0` for a new one), and the `meta` (`alt_text`,
/// `file_name`) entered for each key.
#[derive(Clone, Debug, Default)]
pub struct MediaUpload {
    pub files: Vec<(String, MediaFile)>,
    pub meta: Value,
}

/// The `$data` the media repositories read, keyed by upload type (`images`, `videos`).
pub type MediaData = HashMap<String, MediaUpload>;

/// Port of `ProductMediaRepository::upload` over the media `table` (`product_images` or
/// `product_videos`): stores the new files of `data[upload_file_type]` in their posted order,
/// renames the kept ones from their meta and saves their alt text, and deletes the media the form
/// no longer lists.
pub async fn upload(table: &str, data: &MediaData, product: &Product, upload_file_type: &str) -> laravel::Result<()> {
    let mut previous_ids: Vec<u32> = db::table(table)
        .filter(col("product_id").eq(product.id))
        .order_by("position")
        .pluck("id")
        .await?;

    let given = data.get(upload_file_type);
    let mut position = 0u32;

    for (key, file) in given.map(|given| given.files.as_slice()).unwrap_or_default() {
        let meta = given.map_or(&Value::Null, |given| &given.meta[key.as_str()]);

        let id = match file {
            MediaFile::Upload(file) => {
                let checksum = hex::encode(Sha256::digest(file.read(&laravel::config().app.base_path).await?));
                let path = store_uploaded_file(file, product, meta, table == "product_images").await?;
                let columns = |values: Values| match table {
                    "product_images" => values.set("sha256", checksum),
                    _ => values,
                };

                let existing = match key.parse::<u32>() {
                    Ok(id) if previous_ids.contains(&id) => db::table(table)
                        .filter(col("id").eq(id))
                        .value::<String>("path")
                        .await?
                        .map(|existing_path| (id, existing_path)),
                    _ => None,
                };

                position += 1;

                match existing {
                    Some((id, existing_path)) => {
                        previous_ids.retain(|previous_id| *previous_id != id);

                        delete_after_commit(existing_path).await?;

                        db::table(table)
                            .filter(col("id").eq(id))
                            .update(columns(Values::new().set("path", path).set("position", position)))
                            .await?;

                        id
                    }
                    None => {
                        let id = db::table(table)
                            .insert_get_id(
                                columns(
                                    Values::new()
                                        .set("type", upload_file_type)
                                        .set("path", path)
                                        .set("product_id", product.id)
                                        .set("position", position),
                                ),
                                "id",
                            )
                            .await?;

                        u32::try_from(id).unwrap_or_default()
                    }
                }
            }
            MediaFile::Existing => {
                let Ok(id) = key.parse::<u32>() else {
                    continue;
                };

                if !previous_ids.contains(&id) {
                    continue;
                }
                previous_ids.retain(|previous_id| *previous_id != id);

                let Some(path) = db::table(table)
                    .filter(col("id").eq(id))
                    .value::<String>("path")
                    .await?
                else {
                    continue;
                };

                let old_path = path.clone();
                let path = media_file_name::rename(&path, meta["file_name"].as_str()).await?;
                let renamed = old_path != path;

                position += 1;

                db::table(table)
                    .filter(col("id").eq(id))
                    .update(Values::new().set("path", path).set("position", position))
                    .await?;

                if renamed && table == "product_images" {
                    media_variants::enqueue(id).await?;
                }
                id
            }
        };
        if table == "product_images" && matches!(file, MediaFile::Upload(_)) {
            media_variants::enqueue(id).await?;
        }

        if table == "product_images"
            && let Some(alt_text) = meta.get("alt_text")
        {
            save_alt_text(id, alt_text).await?;
        }
    }

    for id in previous_ids {
        let Some(path) = db::table(table)
            .filter(col("id").eq(id))
            .value::<String>("path")
            .await?
        else {
            continue;
        };

        delete_after_commit(path).await?;
        if table == "product_images" {
            media_variants::forget(id).await?;
        }

        db::table(table).filter(col("id").eq(id)).delete().await?;
    }

    Ok(())
}

/// `ProductMediaRepository::getProductDirectory`.
pub fn product_directory(product: &Product) -> String {
    format!("products/{}", product.id)
}

/// `ProductMediaRepository::storeUploadedFile`: stores a new upload and returns its path; images
/// keep their original bytes and detected extension, so the requested name only
/// ever sets the base name.
async fn store_uploaded_file(
    file: &Attachment,
    product: &Product,
    meta: &Value,
    image: bool,
) -> laravel::Result<String> {
    let directory = product_directory(product);

    let requested_name = meta["file_name"].as_str();

    let contents = file.read(&laravel::config().app.base_path).await?;

    if image {
        let extension = media_variants::source_extension(&contents)?;
        let path = media_file_name::resolve(&directory, requested_name, extension).await?;
        storage::put(&path, contents).await?;
        return Ok(path);
    }

    if requested_name.is_some_and(|name| !name.trim().is_empty()) {
        let extension = media_file_name::extension(&file.file_name, &contents);

        let path = media_file_name::resolve(&directory, requested_name, &extension).await?;

        storage::put(&path, contents).await?;

        return Ok(path);
    }

    // `$file->store($directory)`: a random name with the extension its contents show.
    let hash = laravel::str::random(40);
    let path = match infer::get(&contents) {
        Some(kind) => format!("{directory}/{hash}.{}", kind.extension()),
        None => format!("{directory}/{hash}"),
    };

    storage::put(&path, contents).await?;

    Ok(path)
}

/// `ProductMediaRepository::saveAltText`: the image's alt text in every requested locale.
async fn save_alt_text(image_id: u32, alt_text: &Value) -> laravel::Result<()> {
    let alt_text = (!alt_text.is_null()).then(|| display(alt_text));

    for locale in core::load().await?.requested_locale_codes() {
        let existing: Option<u32> = db::table("product_image_translations")
            .filter(col("product_image_id").eq(image_id))
            .filter(col("locale").eq(locale.as_str()))
            .value("id")
            .await?;

        match existing {
            Some(id) => {
                db::table("product_image_translations")
                    .filter(col("id").eq(id))
                    .update(Values::new().set("alt_text", alt_text.clone()))
                    .await?;
            }
            None => {
                db::table("product_image_translations")
                    .insert(vec![
                        Values::new()
                            .set("product_image_id", image_id)
                            .set("locale", locale)
                            .set("alt_text", alt_text.clone()),
                    ])
                    .await?;
            }
        }
    }

    Ok(())
}

pub(crate) async fn delete_after_commit(path: String) -> laravel::Result<()> {
    db::after_commit(move || async move {
        storage::delete(&path).await?;
        Ok(())
    })
    .await
}
