//! Port of `packages/Webkul/Product/src/ProductImage.php` and the image cache's `image_urls`
//! helper.

use std::collections::BTreeMap;

use laravel::storage;

use crate::image_cache;
use crate::models::product::{Product, ProductImage};

/// `Webkul\ImageCache\TemplateRegistry::PRODUCT_IMAGES`: the templates product images are cached in.
pub const PRODUCT_IMAGES: &str = "product_images";

/// Port of `Webkul\Product\ProductImage::getGalleryImages`: the image cache URLs
/// (`small_image_url`, `medium_image_url`, `large_image_url`, `original_image_url`) of each of
/// the product's images whose file is on the store's disk.
pub async fn gallery_images(product: &Product) -> laravel::Result<Vec<BTreeMap<String, String>>> {
    let images = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position)
        .order_by(ProductImage::id)
        .get()
        .await?;

    let mut gallery = Vec::new();

    for image in images {
        if !storage::exists(&image.path).await? {
            continue;
        }

        let urls = image_cache::image_urls(&image.path, Some(PRODUCT_IMAGES)).await?;

        gallery.push(
            urls.into_iter()
                .map(|(key, url)| (key, url.as_str().map(str::to_owned).unwrap_or_default()))
                .collect(),
        );
    }

    Ok(gallery)
}

/// Port of the `image_urls($path, $templates)` helper: the image cache URL of the path in each
/// template, keyed `<template>_image_url`.
///
/// # Panics
///
/// Panics when the store's disk cannot build a stored file's url while the image cache route is
/// off.
pub fn image_urls(path: &str, templates: &str) -> BTreeMap<String, String> {
    image_cache::urls(path, Some(templates))
        .unwrap_or_else(|error| panic!("the urls of [{path}] cannot be built: {error}"))
        .into_iter()
        .map(|(key, url)| (key, url.as_str().map(str::to_owned).unwrap_or_default()))
        .collect()
}
