//! Port of the per-type product controllers under
//! `Webkul\Admin\Http\Controllers\Catalog\Product`: the options the edit page and the admin
//! cart read of a bundle, configurable, downloadable, grouped, simple or virtual product, and the
//! files of a downloadable product.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::storage::{self, FileResponse};
use serde_json::{Value, json};

use crate::models::product::{
    Product, ProductBundleOption, ProductBundleOptionProduct, ProductCustomizableOption,
    ProductCustomizableOptionPrice, ProductDownloadableLink, ProductDownloadableSample, ProductGroupedProduct,
};
use crate::product::helpers::configurable_option;
use crate::product::type_instance::type_instance;
use crate::product::types;
use crate::support::core;
use crate::support::translator;

/// `ConfigurableController::options`: the super attributes and variant index of a configurable
/// product, without the storefront's sized image urls.
pub async fn configurable(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;

    let allowed = configurable_option::get_allowed_variants(&product).await?;
    let (options, index) = configurable_option::get_options(&product, &allowed).await?;

    Ok(Json(json!({
        "data": {
            "attributes": configurable_option::get_attributes_data(&product, &options, false).await?,
            "index": index,
        },
    })))
}

/// `BundleController::options`: `BundleOption::getBundleConfig($product)`.
pub async fn bundle(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;

    let mut options = Vec::new();

    for option in ProductBundleOption::query()
        .filter(ProductBundleOption::product_id.eq(product.id))
        .order_by(ProductBundleOption::id)
        .get()
        .await?
    {
        let products = bundle_option_products(&option).await?;

        if !option.is_required && products.is_empty() {
            continue;
        }

        options.push(json!({
            "id": option.id,
            "label": translated("product_bundle_option_translations", "product_bundle_option_id", option.id, "label").await?,
            "type": option.r#type,
            "is_required": option.is_required,
            "products": products,
            "sort_order": option.sort_order,
        }));
    }

    options.sort_by_key(|option| option["sort_order"].as_i64());

    Ok(Json(json!({ "data": { "options": options } })))
}

/// `BundleOption::getOptionProducts($option)`: the saleable products of the option, by sort
/// order.
async fn bundle_option_products(option: &ProductBundleOption) -> laravel::Result<Vec<Value>> {
    let core = core::load().await?;
    let mut products = Vec::new();

    for bundle_option_product in ProductBundleOptionProduct::query()
        .filter(ProductBundleOptionProduct::product_bundle_option_id.eq(option.id))
        .order_by(ProductBundleOptionProduct::id)
        .get()
        .await?
    {
        let Some(product) = Product::find(bundle_option_product.product_id).await? else {
            continue;
        };

        if !type_instance(&product).is_saleable().await? {
            continue;
        }

        let inventory: i64 = db::table("product_inventories")
            .filter(col("product_id").eq(product.id))
            .sum("qty")
            .await?
            .unwrap_or_default();

        let price = product.attribute_value("price").await?.as_f64().unwrap_or_default();
        let minimal_price = types::minimal_price(&product).await?;

        products.push(json!({
            "id": bundle_option_product.id,
            "qty": bundle_option_product.qty,
            "price": {
                "regular": {
                    "price": core.convert_price(price, None).await?,
                    "formatted_price": core.currency(price).await?,
                },
                "final": {
                    "price": core.convert_price(minimal_price, None).await?,
                    "formatted_price": core.currency(minimal_price).await?,
                },
            },
            "name": product.attribute_value("name").await?,
            "product_id": bundle_option_product.product_id,
            "is_default": bundle_option_product.is_default,
            "sort_order": bundle_option_product.sort_order,
            "in_stock": inventory >= i64::from(bundle_option_product.qty),
            "inventory": inventory,
        }));
    }

    products.sort_by_key(|product| product["sort_order"].as_i64());

    Ok(products)
}

/// `GroupedController::options`: the saleable products of the group, by sort order.
pub async fn grouped(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;
    let core = core::load().await?;

    let mut products = Vec::new();

    for option in ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(product.id))
        .order_by(ProductGroupedProduct::sort_order)
        .get()
        .await?
    {
        let Some(associated_product) = Product::find(option.associated_product_id).await? else {
            continue;
        };

        let type_instance = type_instance(&associated_product);

        if !type_instance.is_saleable().await? {
            continue;
        }

        let price = type_instance.final_price(None).await?;

        products.push(json!({
            "id": associated_product.id,
            "name": associated_product.attribute_value("name").await?,
            "qty": option.qty,
            "price": price,
            "formatted_price": core.format_base_price(Some(price)),
        }));
    }

    Ok(Json(json!({ "data": products })))
}

/// `DownloadableController::options`: the product's links with their prices.
pub async fn downloadable(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;
    let core = core::load().await?;

    let mut links = Vec::new();

    for link in ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product.id))
        .order_by(ProductDownloadableLink::id)
        .get()
        .await?
    {
        let price = link.price.to_string().parse::<f64>().unwrap_or_default();

        links.push(json!({
            "id": link.id,
            "title": translated("product_downloadable_link_translations", "product_downloadable_link_id", link.id, "title").await?,
            "price": link.price,
            "formatted_price": core.format_base_price(Some(price)),
        }));
    }

    Ok(Json(json!({ "data": links })))
}

/// `DownloadableController::downloadLinkFile`: a link's own file or its sample, kept out of the
/// web root.
pub async fn link_file(Params((id, r#type)): Params<(u32, String)>) -> laravel::Result<FileResponse> {
    if !matches!(r#type.as_str(), "file" | "sample_file") {
        return Err(laravel::abort(404));
    }

    let link = ProductDownloadableLink::find_or_fail(id).await?;

    let (path, name) = if r#type == "file" {
        (link.file, link.file_name)
    } else {
        (link.sample_file, link.sample_file_name)
    };

    stored_file_download(path, name).await
}

/// `DownloadableController::downloadSampleFile`: a downloadable sample's file.
pub async fn sample_file(Params(id): Params<u32>) -> laravel::Result<FileResponse> {
    let sample = ProductDownloadableSample::find_or_fail(id).await?;

    stored_file_download(sample.file, sample.file_name).await
}

/// `StoredFile::download($path, $name)`: the file from the private disk, or the default one,
/// whichever holds it.
async fn stored_file_download(path: Option<String>, name: Option<String>) -> laravel::Result<FileResponse> {
    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Err(laravel::abort(404));
    };

    for disk in [
        storage::disk("private")?,
        storage::disk(&laravel::config().filesystems.default)?,
    ] {
        if disk.exists(&path).await? {
            let response = disk.download(&path)?;

            return Ok(match name.filter(|name| !name.is_empty()) {
                Some(name) => response.name(name),
                None => response,
            });
        }
    }

    Err(laravel::abort(404))
}

/// `SimpleController::customizableOptions` and `VirtualController::customizableOptions`: the
/// product's customizable options with their prices, and its minimal price.
pub async fn customizable_options(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;

    let mut options = Vec::new();

    for option in ProductCustomizableOption::query()
        .filter(ProductCustomizableOption::product_id.eq(product.id))
        .order_by(ProductCustomizableOption::id)
        .get()
        .await?
    {
        let prices = ProductCustomizableOptionPrice::query()
            .filter(ProductCustomizableOptionPrice::product_customizable_option_id.eq(option.id))
            .order_by(ProductCustomizableOptionPrice::id)
            .get()
            .await?;

        let label = translated(
            "product_customizable_option_translations",
            "product_customizable_option_id",
            option.id,
            "label",
        )
        .await?;

        let mut data = serde_json::to_value(&option)?;
        data["label"] = label;
        data["product"] = serde_json::to_value(&product)?;
        data["customizable_option_prices"] = serde_json::to_value(prices)?;

        options.push(data);
    }

    Ok(Json(json!({
        "data": options,
        "meta": { "initial_price": types::minimal_price(&product).await? },
    })))
}

/// A translated column of the row in the app's locale.
async fn translated(table: &str, foreign_key: &str, id: u32, column: &str) -> laravel::Result<Value> {
    let value: Option<String> = db::table(table)
        .filter(col(foreign_key).eq(id))
        .filter(col("locale").eq(translator::locale()))
        .value::<Option<String>>(column)
        .await?
        .flatten();

    Ok(json!(value))
}
