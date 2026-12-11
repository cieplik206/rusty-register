//! What `Webkul\Product\Type\Downloadable` does with a cart: the links a line buys
//! (`prepareForCart`), their labels (`getAdditionalOptions`), the comparison of two requests
//! (`compareOptions`) and the line's repricing (`validateCartItem`).

use laravel::model::update;
use serde_json::{Value, json};

use super::type_instance::{
    CartItemValidationResult, CartRequestRefused, TypeInstance, decimal, is_cart_item_inactive, loose_equals, round,
};
use super::types;
use crate::models::checkout::{Cart, CartItem};
use crate::models::product::{ProductDownloadableLink, ProductDownloadableLinkTranslation};
use crate::support::core::{self, config::display};
use crate::support::translator::{self, trans};

async fn links(product_id: u32) -> laravel::Result<Vec<ProductDownloadableLink>> {
    ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product_id))
        .order_by(ProductDownloadableLink::id)
        .get()
        .await
}

/// `in_array($link->id, $links)`: a loose comparison with each requested id.
fn is_requested(link: &ProductDownloadableLink, requested: &Value) -> bool {
    requested
        .as_array()
        .is_some_and(|ids| ids.iter().any(|id| loose_equals(&json!(link.id), id)))
}

/// `(array) $value`.
fn as_list(value: Option<&Value>) -> Vec<Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(values)) => values.clone(),
        Some(Value::Object(values)) => values.values().cloned().collect(),
        Some(value) => vec![value.clone()],
    }
}

/// Port of `Downloadable::prepareForCart`: the product's line, priced with the links it buys.
pub async fn prepare_downloadable(
    downloadable: &TypeInstance,
    cart: &Cart,
    mut data: Value,
) -> laravel::Result<Vec<Value>> {
    let links = links(downloadable.product.id).await?;
    let requested = as_list(data.get("links"));

    // `pluck('id')->intersect(...)` compares the ids as strings.
    let chosen: Vec<Value> = links
        .iter()
        .filter(|link| requested.iter().any(|id| display(id) == link.id.to_string()))
        .map(|link| json!(link.id))
        .collect();

    if chosen.is_empty() {
        return Err(CartRequestRefused {
            message: trans("product::app.checkout.cart.missing-links", &[]),
        }
        .into());
    }

    if let Some(data) = data.as_object_mut() {
        data.insert(String::from("links"), Value::Array(chosen.clone()));
    }

    let mut products = downloadable.prepare_own_line(cart, data).await?;
    let core = core::load().await?;
    let chosen = Value::Array(chosen);

    for link in &links {
        if !is_requested(link, &chosen) {
            continue;
        }

        let base = link.price.to_f64().unwrap_or_default();
        let price = core.convert_price(base, None).await?;
        let line = &mut products[0];
        let quantity = line["quantity"].as_f64().unwrap_or_default();
        let total = core.convert_price(base, None).await? * quantity;

        add(line, "price", price);
        add(line, "price_incl_tax", price);
        add(line, "base_price", base);
        add(line, "base_price_incl_tax", base);
        add(line, "total", total);
        add(line, "total_incl_tax", total);
        add(line, "base_total", base * quantity);
    }

    Ok(products)
}

fn add(line: &mut Value, key: &str, amount: f64) {
    line[key] = json!(line[key].as_f64().unwrap_or_default() + amount);
}

/// Port of `Downloadable::compareOptions`.
pub fn compare_downloadable_options(product_id: u32, options1: &Value, options2: &Value) -> bool {
    if !loose_equals(&json!(product_id), &options2["product_id"]) {
        return false;
    }

    let isset = |options: &Value| options.get("links").is_some_and(|links| !links.is_null());

    isset(options1) && isset(options2) && options1["links"] == options2["links"]
}

/// Port of `Downloadable::getAdditionalOptions`: the request, with the titles of the links it buys.
pub async fn downloadable_additional_options(product_id: u32, mut data: Value) -> laravel::Result<Value> {
    let links = links(product_id).await?;
    let ids: Vec<u32> = links.iter().map(|link| link.id).collect();
    let translations = ProductDownloadableLinkTranslation::query()
        .filter(ProductDownloadableLinkTranslation::product_downloadable_link_id.is_in(ids))
        .get()
        .await?;

    let locale = translator::locale();
    let fallback = translator::fallback_locale();
    let title = |link: &ProductDownloadableLink, locale: &str| {
        translations
            .iter()
            .find(|translation| translation.product_downloadable_link_id == link.id && translation.locale == locale)
            .and_then(|translation| translation.title.clone())
    };

    let mut labels = Vec::new();
    for link in &links {
        if is_requested(link, &data["links"]) {
            let label = match title(link, &locale) {
                Some(title) if !title.is_empty() => Some(title),
                current => title(link, &fallback).or(current),
            };
            labels.push(label.unwrap_or_default());
        }
    }

    let attribute = json!({
        "attribute_name": "Downloads",
        "option_id": 0,
        "option_label": labels.join(", "),
    });

    match data.get_mut("attributes") {
        Some(Value::Array(attributes)) if !attributes.is_empty() => attributes[0] = attribute,
        Some(Value::Object(attributes)) => {
            attributes.insert(String::from("0"), attribute);
        }
        _ => data["attributes"] = json!([attribute]),
    }

    Ok(data)
}

/// Port of `Downloadable::validateCartItem`: the line repriced with the links it buys.
pub async fn validate_downloadable_item(
    downloadable: &TypeInstance,
    item: &CartItem,
) -> laravel::Result<CartItemValidationResult> {
    let mut validation = CartItemValidationResult::default();

    if is_cart_item_inactive(item).await? {
        validation.item_inactive = true;

        return Ok(validation);
    }

    let product = downloadable.data().await?;
    let (channel_id, group_id) = types::current_pricing().await?;
    let quantity = i32::try_from(item.quantity).unwrap_or(i32::MAX);

    let mut base_price = types::final_price_of(&product, Some(quantity), channel_id, group_id);
    let requested = item
        .additional
        .as_ref()
        .and_then(|additional| additional.get("links"))
        .cloned()
        .unwrap_or(Value::Null);

    for link in links(item.product_id).await? {
        if is_requested(&link, &requested) {
            base_price += link.price.to_f64().unwrap_or_default();
        }
    }

    let base_price = round(base_price, 2);

    let item_base_price = if crate::tax::is_inclusive_tax_product_prices().await? {
        item.base_price_incl_tax.to_f64().unwrap_or_default()
    } else {
        item.base_price.to_f64().unwrap_or_default()
    };

    if base_price == item_base_price {
        return Ok(validation);
    }

    let core = core::load().await?;
    let price = core.convert_price(base_price, None).await?;
    let base_total = base_price * f64::from(item.quantity);
    let total = core.convert_price(base_total, None).await?;

    let mut item = item.clone();
    update!(item {
        base_price: decimal(base_price),
        base_price_incl_tax: decimal(base_price),
        price: decimal(price),
        price_incl_tax: decimal(price),
        base_total: decimal(base_total),
        base_total_incl_tax: decimal(base_total),
        total: decimal(total),
        total_incl_tax: decimal(total),
    })
    .await?;

    Ok(validation)
}
