use app::models::product::{Product, ProductBundleOption, ProductBundleOptionProduct, ProductGroupedProduct};

mod indexers;
mod product_customizable_option_repository;
mod product_image_urls;
mod product_repository;
mod review_helper;
mod search;
mod types;

/// `$configurable->variants`.
async fn variants_of(configurable: &Product) -> laravel::Result<Vec<Product>> {
    Product::query()
        .filter(Product::parent_id.eq(configurable.id))
        .get()
        .await
}

/// `$grouped->grouped_products->pluck('associated_product_id')`.
async fn associated_product_ids(grouped: &Product) -> laravel::Result<Vec<u32>> {
    Ok(ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(grouped.id))
        .get()
        .await?
        .into_iter()
        .map(|link| link.associated_product_id)
        .collect())
}

/// `$bundle->bundle_options->first()->bundle_option_products->pluck('product_id')`.
async fn first_bundle_option_product_ids(bundle: &Product) -> laravel::Result<Vec<u32>> {
    let option = ProductBundleOption::query()
        .filter(ProductBundleOption::product_id.eq(bundle.id))
        .first()
        .await?
        .expect("the bundle has an option");

    Ok(ProductBundleOptionProduct::query()
        .filter(ProductBundleOptionProduct::product_bundle_option_id.eq(option.id))
        .get()
        .await?
        .into_iter()
        .map(|option_product| option_product.product_id)
        .collect())
}

/// `$product->url_key`.
async fn url_key(product: &Product) -> laravel::Result<String> {
    Ok(product
        .attribute_value("url_key")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}
