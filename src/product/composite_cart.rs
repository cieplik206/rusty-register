//! What `Webkul\Product\Type\Grouped` and `Webkul\Product\Type\Bundle` do with a cart: the lines
//! they add (`prepareForCart`), the bundle's options (`compareOptions`, `getAdditionalOptions`)
//! and its repricing from its children (`validateCartItem`).

use laravel::model::update;
use serde_json::{Map, Value, json};

use super::data::{is_empty, to_number};
use super::type_instance::{
    CartItemValidationResult, CartRequestRefused, InsufficientProductInventory, TypeInstance, decimal,
    is_cart_item_inactive, loose_equals, round, type_instance,
};
use super::types;
use crate::models::checkout::{Cart, CartItem};
use crate::models::product::{
    Product, ProductBundleOption, ProductBundleOptionProduct, ProductBundleOptionTranslation, ProductGroupedProduct,
};
use crate::support::core::{self, config::display};
use crate::support::translator::{self, trans};

fn refused(key: &str) -> laravel::Error {
    CartRequestRefused {
        message: trans(key, &[]),
    }
    .into()
}

fn insufficient() -> laravel::Error {
    InsufficientProductInventory {
        message: trans("product::app.checkout.cart.inventory-warning", &[]),
    }
    .into()
}

/// `(int) $value`.
fn int(value: Option<&Value>) -> i64 {
    value.and_then(to_number).map_or(0, |number| number as i64)
}

/// Port of `Grouped::prepareForCart`: a line for each associated product the request asks for.
pub async fn prepare_grouped(grouped: &TypeInstance, cart: &Cart, data: Value) -> laravel::Result<Vec<Value>> {
    let Some(quantities) = data.get("qty").and_then(Value::as_object) else {
        return Err(refused("product::app.checkout.cart.missing-options"));
    };

    let associated_ids: Vec<u32> = ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(grouped.product.id))
        .get()
        .await?
        .into_iter()
        .map(|link| link.associated_product_id)
        .collect();

    let mut products = Vec::new();

    for (product_id, qty) in quantities {
        let Ok(product_id) = product_id.parse::<u32>() else {
            continue;
        };

        if int(Some(qty)) < 1 || !associated_ids.contains(&product_id) {
            continue;
        }

        let product = Product::find_or_fail(product_id).await?;

        if product.r#type != "simple" {
            return Err(refused("product::app.checkout.cart.selected-products-simple"));
        }

        let lines = type_instance(&product)
            .prepare_for_cart(cart, json!({ "product_id": product_id, "quantity": qty }))
            .await?;

        products.extend(lines);
    }

    if products.is_empty() {
        return Err(refused("product::app.checkout.cart.integrity.qty-missing"));
    }

    Ok(products)
}

/// Port of `Bundle::prepareForCart`: the bundle's line, priced as the sum of its children's
/// totals, followed by a line for each chosen option product.
pub async fn prepare_bundle(bundle: &TypeInstance, cart: &Cart, data: Value) -> laravel::Result<Vec<Value>> {
    let mut data = match data {
        Value::Object(map) => map,
        _ => Map::new(),
    };

    let bundle_quantity =
        bundle.handle_quantity(int(data.get("quantity")).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32);

    if data.get("bundle_options").is_none_or(is_empty) {
        return Err(refused("product::app.checkout.cart.missing-options"));
    }

    let own = own_bundle_options(bundle.product.id, &data["bundle_options"]).await?;
    let options = filtered(validate_bundle_option_for_cart(own));

    if is_empty(&options) {
        return Err(refused("product::app.checkout.cart.missing-options"));
    }

    data.insert("bundle_options".into(), options);

    let loaded = super::data::Loader::new().load(&bundle.product).await?;
    let requested = int(data.get("quantity")).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;

    if !types::have_sufficient_quantity(&loaded, requested) {
        return Err(insufficient());
    }

    let mut products = bundle.prepare_own_line(cart, Value::Object(data.clone())).await?;

    for (product_id, child_data) in cart_child_products(&Value::Object(data.clone())).await? {
        let product = Product::find_or_fail(product_id).await?;

        if product.r#type != "simple" {
            return Err(refused("product::app.checkout.cart.selected-products-simple"));
        }

        let child = type_instance(&product);
        let child_quantity = int(child_data.get("quantity")) * i64::from(bundle_quantity);

        if !child
            .have_sufficient_quantity(child_quantity.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
            .await?
        {
            return Err(insufficient());
        }

        if !child.is_saleable().await? {
            continue;
        }

        let mut request = child_data.clone();
        request["parent_id"] = json!(bundle.product.id);

        let mut lines = child.prepare_for_cart(cart, request).await?;
        let Some(line) = lines.first_mut() else {
            continue;
        };
        line["parent_id"] = json!(bundle.product.id);

        let total = number(&line["total"]);
        let base_total = number(&line["base_total"]);
        let total_weight = number(&line["total_weight"]);

        let parent = &mut products[0];
        for (key, amount) in [
            ("price", total),
            ("price_incl_tax", total),
            ("base_price", base_total),
            ("base_price_incl_tax", base_total),
            ("total", total),
            ("total_incl_tax", total),
            ("base_total", base_total),
            ("base_total_incl_tax", base_total),
            ("weight", total_weight),
        ] {
            parent[key] = json!(number(&parent[key]) + amount);
        }

        products.extend(lines);
    }

    let parent = &mut products[0];
    let quantity = number(&parent["quantity"]);
    let total_weight = number(&parent["weight"]) * quantity;
    let total = number(&parent["base_total"]) * quantity;
    parent["total_weight"] = json!(total_weight);
    parent["base_total_weight"] = json!(total_weight);
    parent["total"] = json!(total);
    parent["base_total"] = json!(total);

    Ok(products)
}

fn number(value: &Value) -> f64 {
    to_number(value).unwrap_or(0.0)
}

/// Port of `Bundle::ownBundleOptions`: the posted options that belong to this bundle.
async fn own_bundle_options(product_id: u32, bundle_options: &Value) -> laravel::Result<Value> {
    let own_ids: Vec<u32> = ProductBundleOption::query()
        .filter(ProductBundleOption::product_id.eq(product_id))
        .get()
        .await?
        .into_iter()
        .map(|option| option.id)
        .collect();

    let owned = entries(bundle_options)
        .into_iter()
        .filter(|(key, _)| key.parse::<u32>().is_ok_and(|id| own_ids.contains(&id)))
        .collect();

    Ok(Value::Object(owned))
}

/// A PHP array's entries, keyed as PHP keys them.
fn entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

/// Port of `Bundle::validateBundleOptionForCart`: empty values dropped, the rest cast to integers,
/// at every level.
fn validate_bundle_option_for_cart(value: Value) -> Value {
    let mut out = Map::new();

    for (key, value) in entries(&value) {
        if value.is_array() || value.is_object() {
            out.insert(key, validate_bundle_option_for_cart(value));
        } else if !is_empty(&value) {
            out.insert(key, json!(int(Some(&value))));
        }
    }

    Value::Object(out)
}

/// `array_filter($options)`: the options left with any product.
fn filtered(options: Value) -> Value {
    Value::Object(
        entries(&options)
            .into_iter()
            .filter(|(_, value)| !is_empty(value))
            .collect(),
    )
}

/// Port of `Bundle::getCartChildProducts`: each chosen option product's product with the quantity
/// the bundle holds of it, quantities of a product chosen twice added up.
async fn cart_child_products(data: &Value) -> laravel::Result<Vec<(u32, Value)>> {
    let mut products: Vec<(u32, Value)> = Vec::new();

    for (option_id, option_product_ids) in entries(&data["bundle_options"]) {
        let Ok(option_id) = option_id.parse::<u32>() else {
            continue;
        };

        for (_, option_product_id) in entries(&option_product_ids) {
            if is_empty(&option_product_id) {
                continue;
            }

            let Some(option_product) = ProductBundleOptionProduct::query()
                .filter(ProductBundleOptionProduct::id.eq(int(Some(&option_product_id)) as u32))
                .filter(ProductBundleOptionProduct::product_bundle_option_id.eq(option_id))
                .first()
                .await?
            else {
                continue;
            };

            let Some(product) = Product::find(option_product.product_id).await? else {
                continue;
            };

            if !type_instance(&product).is_saleable().await? {
                continue;
            }

            let qty = if option_product.is_user_defined {
                data["bundle_option_qty"]
                    .get(option_id.to_string())
                    .cloned()
                    .unwrap_or(json!(option_product.qty))
            } else {
                json!(option_product.qty)
            };

            match products.iter_mut().find(|(id, _)| *id == option_product.product_id) {
                Some((_, existing)) => {
                    existing["quantity"] = json!(number(&existing["quantity"]) as i64 + int(Some(&qty)));
                }
                None => products.push((
                    option_product.product_id,
                    json!({ "product_id": option_product.product_id, "quantity": qty }),
                )),
            }
        }
    }

    Ok(products)
}

/// Port of `Bundle::compareOptions`: the same options with the same quantities.
pub async fn compare_bundle_options(options1: &Value, options2: &Value) -> laravel::Result<bool> {
    let (Some(first), Some(second)) = (
        options1.get("bundle_options").filter(|value| !value.is_null()),
        options2.get("bundle_options").filter(|value| !value.is_null()),
    ) else {
        return Ok(false);
    };

    if !loose_equals(first, second) {
        return Ok(false);
    }

    let quantities = option_quantities(options2).await?;

    Ok(loose_equals(
        options1.get("bundle_option_qty").unwrap_or(&Value::Null),
        &quantities,
    ))
}

/// Port of `Bundle::getOptionQuantities`: each chosen option's quantity, the posted one else the
/// option product's own.
async fn option_quantities(data: &Value) -> laravel::Result<Value> {
    let mut quantities = Map::new();

    for (option_id, option_product_ids) in entries(&data["bundle_options"]) {
        for (_, option_product_id) in entries(&option_product_ids) {
            if is_empty(&option_product_id) {
                continue;
            }

            if let Some(qty) = data["bundle_option_qty"].get(&option_id).filter(|qty| !qty.is_null()) {
                quantities.insert(option_id.clone(), qty.clone());

                continue;
            }

            let option_product = ProductBundleOptionProduct::query()
                .find_or_fail(int(Some(&option_product_id)) as u32)
                .await?;

            quantities.insert(option_id.clone(), json!(option_product.qty));
        }
    }

    Ok(Value::Object(quantities))
}

/// Port of `Bundle::getAdditionalOptions`: the request with an attribute for each chosen option
/// (`2 x Name $10.00`) and the quantity of each option.
pub async fn bundle_additional_options(mut data: Value) -> laravel::Result<Value> {
    let mut quantities = match data.get("bundle_option_qty") {
        Some(Value::Object(map)) => map.clone(),
        Some(value) => entries(value).into_iter().collect(),
        None => Map::new(),
    };

    let option_ids: Vec<u32> = entries(&data["bundle_options"])
        .into_iter()
        .filter_map(|(key, _)| key.parse().ok())
        .collect();

    let options = ProductBundleOption::query()
        .filter(ProductBundleOption::id.is_in(option_ids))
        .order_by(ProductBundleOption::sort_order)
        .get()
        .await?;

    let core = core::load().await?;
    let mut attributes = Vec::new();

    for option in &options {
        let mut labels = Vec::new();

        for (_, option_product_id) in entries(&data["bundle_options"][option.id.to_string()]) {
            if is_empty(&option_product_id) {
                continue;
            }

            let Some(option_product) = ProductBundleOptionProduct::find(int(Some(&option_product_id)) as u32).await?
            else {
                continue;
            };

            let posted = data["bundle_option_qty"]
                .get(option.id.to_string())
                .filter(|qty| !qty.is_null());
            let qty = posted.cloned().unwrap_or(json!(option_product.qty));

            if posted.is_none() {
                quantities.insert(option.id.to_string(), qty.clone());
            }

            let product = Product::find_or_fail(option_product.product_id).await?;
            let mut label = format!(
                "{} x {}",
                display(&qty),
                display(&product.attribute_value("name").await?)
            );

            let price = types::minimal_price(&product).await?;

            if price != 0.0 {
                label.push(' ');
                label.push_str(&core.currency(price).await?);
            }

            labels.push(label);
        }

        if !labels.is_empty() {
            attributes.push(json!({
                "attribute_name": option_label(option.id).await?,
                "option_id": option.id,
                "option_label": labels.join(", "),
            }));
        }
    }

    data["attributes"] = Value::Array(attributes);
    data["bundle_option_qty"] = Value::Object(quantities);

    Ok(data)
}

/// `$option->label`: the translation of the current locale, else of the fallback locale.
async fn option_label(option_id: u32) -> laravel::Result<Option<String>> {
    let translations = ProductBundleOptionTranslation::query()
        .filter(ProductBundleOptionTranslation::product_bundle_option_id.eq(option_id))
        .get()
        .await?;

    let of = |locale: &str| {
        translations
            .iter()
            .find(|translation| translation.locale == locale)
            .and_then(|translation| translation.label.clone())
    };

    Ok(match of(&translator::locale()) {
        Some(label) if !label.is_empty() => Some(label),
        current => of(&translator::fallback_locale()).or(current),
    })
}

/// Port of `Bundle::validateCartItem`: the bundle repriced as the sum of its children, each
/// validated in turn.
pub async fn validate_bundle_item(item: &CartItem) -> laravel::Result<CartItemValidationResult> {
    let mut validation = CartItemValidationResult::default();

    if is_cart_item_inactive(item).await? {
        validation.item_inactive = true;

        return Ok(validation);
    }

    let mut base_price = 0.0;

    let children = CartItem::query()
        .filter(CartItem::parent_id.eq(item.id))
        .order_by(CartItem::id)
        .get()
        .await?;

    for child in children {
        let Some(product) = Product::find(child.product_id).await? else {
            validation.item_inactive = true;

            continue;
        };

        let child_validation = type_instance(&product).validate_cart_item(&child).await?;

        if child_validation.is_item_inactive() {
            validation.item_inactive = true;
        }

        if child_validation.is_cart_invalid() {
            validation.cart_invalid = true;
        }

        let child = CartItem::find(child.id).await?.unwrap_or(child);
        base_price += child.base_price.to_f64().unwrap_or_default() * f64::from(child.quantity);
    }

    let base_price = round(base_price, 4);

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
    let additional = bundle_additional_options(item.additional.clone().unwrap_or(Value::Null)).await?;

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
        additional: Some(additional),
    })
    .await?;

    Ok(validation)
}
