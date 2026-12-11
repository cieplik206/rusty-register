//! Port of `packages/Webkul/Product/src/Helpers/BundleOption.php`.

use serde_json::{Value, json};

use crate::models::product::{ProductBundleOptionTranslation, ProductInventory};
use crate::product::data::{BundleOption, ProductData};
use crate::product::{prices, types};
use crate::shop::resources::translated;

/// Port of `BundleOption::getBundleConfig`: the bundle's options, as its storefront form reads
/// them.
pub async fn get_bundle_config(product: &ProductData) -> laravel::Result<Value> {
    Ok(json!({ "options": get_options(product).await? }))
}

/// `BundleOption::getOptions`: the bundle's options in their sort order, an optional option
/// without a saleable product left out.
async fn get_options(product: &ProductData) -> laravel::Result<Vec<Value>> {
    let mut options = Vec::new();

    for option in product.bundle_options() {
        let data = get_option_item_data(option).await?;

        if !option.option.is_required && data.1.is_empty() {
            continue;
        }

        options.push((option.option.sort_order, data.0, data.1));
    }

    options.sort_by_key(|(sort_order, _, _)| *sort_order);

    Ok(options
        .into_iter()
        .map(|(_, mut data, products)| {
            data["products"] = Value::Array(products);
            data
        })
        .collect())
}

/// `getOptionItemData($option)`: the option with its saleable products.
async fn get_option_item_data(option: &BundleOption) -> laravel::Result<(Value, Vec<Value>)> {
    let translations = ProductBundleOptionTranslation::query()
        .filter(ProductBundleOptionTranslation::product_bundle_option_id.eq(option.option.id))
        .get()
        .await?;

    let label = translated(
        &translations,
        |translation| translation.locale.as_str(),
        |translation| translation.label.clone(),
    );

    Ok((
        json!({
            "id": option.option.id,
            "label": label,
            "type": option.option.r#type,
            "is_required": option.option.is_required,
            "products": [],
            "sort_order": option.option.sort_order,
        }),
        get_option_products(option).await?,
    ))
}

/// `getOptionProducts($option)`: the option's saleable products in their sort order, each with
/// its prices and stock.
async fn get_option_products(option: &BundleOption) -> laravel::Result<Vec<Value>> {
    let mut products = Vec::new();

    for (link, product) in &option.products {
        if !types::is_saleable(product) {
            continue;
        }

        let inventory: i64 = ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product.product.id))
            .get()
            .await?
            .iter()
            .map(|inventory| i64::from(inventory.qty))
            .sum();

        products.push((
            link.sort_order,
            json!({
                "id": link.id,
                "qty": link.qty,
                "price": prices::product_prices(product).await?,
                "name": product.value("name"),
                "product_id": link.product_id,
                "is_default": link.is_default,
                "sort_order": link.sort_order,
                "in_stock": inventory >= i64::from(link.qty),
                "inventory": inventory,
            }),
        ));
    }

    products.sort_by_key(|(sort_order, _)| *sort_order);

    Ok(products.into_iter().map(|(_, product)| product).collect())
}
