//! `Webkul\Shop\Http\Controllers\ProductController`: a product's file attribute, and the samples
//! of a downloadable product.

use laravel::http::Download;
use laravel::http::client;
use laravel::prelude::*;
use laravel::storage;

use super::input;
use crate::models::product::{Product, ProductAttributeValue, ProductDownloadableLink, ProductDownloadableSample};
use crate::product::data::Loader;
use crate::shop::external_url::validate_external_url;
use crate::support::core::config::display;
use crate::support::stored_file;

/// `isVisibleProduct($productId)`: the product is enabled and shown on its own.
async fn is_visible_product(product_id: u32) -> laravel::Result<bool> {
    let Some(product) = Product::find(product_id).await? else {
        return Ok(false);
    };

    let data = Loader::new().load(&product).await?;

    Ok(data.flag("status") && data.flag("visible_individually"))
}

/// `shop.product.file.download`.
pub async fn download(Params((product_id, attribute_id)): Params<(u32, u32)>) -> laravel::Result<Response> {
    if !is_visible_product(product_id).await? {
        return Err(laravel::abort(404));
    }

    let attribute_value = ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product_id))
        .filter(ProductAttributeValue::attribute_id.eq(attribute_id))
        .first()
        .await?;

    match attribute_value.and_then(|value| value.text_value) {
        Some(path) => Ok(storage::download(&path)?.into_response()),
        None => Ok(().into_response()),
    }
}

/// A copy of the external file, offered under the last segment of its URL.
async fn download_external(url: &str) -> laravel::Result<Response> {
    let file_name = url.rsplit('/').next().unwrap_or_default().to_owned();
    let contents = client::get(url).await?.bytes().clone();

    Ok(Download::new(file_name, contents).into_response())
}

/// `downloadSample()`'s body; any failure is a 404.
async fn sample(sample_type: &str, id: u32) -> laravel::Result<Response> {
    if sample_type == "link" {
        let link = ProductDownloadableLink::find(id)
            .await?
            .ok_or_else(|| laravel::abort(404))?;

        if !is_visible_product(link.product_id).await? {
            return Err(laravel::abort(404));
        }

        if link.sample_type.as_deref() == Some("file") {
            let file = link.sample_file.unwrap_or_default();
            let private_disk = storage::disk("private")?;

            if !private_disk.exists(&file).await? {
                return Err(laravel::abort(404));
            }

            return Ok(private_disk.download(&file)?.into_response());
        }

        let url = link.sample_url.unwrap_or_default();
        if !validate_external_url(&url).await {
            return Err(laravel::abort(404));
        }

        return download_external(&url).await;
    }

    let sample = ProductDownloadableSample::find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    let product = Product::find(sample.product_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    if !Loader::new().load(&product).await?.flag("visible_individually") {
        return Ok(Redirect::back().into_response());
    }

    if sample.r#type == "file" {
        let file = sample.file.unwrap_or_default();
        let name = sample.file_name.filter(|name| !name.is_empty());

        return stored_file::download(&file, name.as_deref()).await;
    }

    let url = sample.url.unwrap_or_default();
    if !validate_external_url(&url).await {
        return Err(laravel::abort(404));
    }

    download_external(&url).await
}

/// `shop.downloadable.download_sample`: `request('type')` and `request('id')` read the input,
/// else the route's parameters.
pub async fn download_sample(Params((route_type, route_id)): Params<(String, String)>) -> laravel::Result<Response> {
    let input = input();

    let sample_type = match &input["type"] {
        serde_json::Value::Null => route_type,
        value => display(value),
    };
    let id = match &input["id"] {
        serde_json::Value::Null => route_id,
        value => display(value),
    };

    let Ok(id) = id.parse::<u32>() else {
        return Err(laravel::abort(404));
    };

    sample(&sample_type, id).await.map_err(|_| laravel::abort(404))
}
