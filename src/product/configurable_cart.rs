//! What `Webkul\Product\Type\Configurable` does with a cart: the parent line priced by the chosen
//! variant and the variant's own line (`prepareForCart`), the chosen options' labels
//! (`getAdditionalOptions`), the comparison of two requests (`compareOptions`) and the line's
//! repricing from its variant (`validateCartItem`).

use laravel::model::update;
use serde_json::{Map, Value, json};

use super::configurable::super_attributes_of;
use super::data::{is_empty, to_number};
use super::helpers::view::{attribute_name, option_label};
use super::type_instance::{
    CartItemValidationResult, CartRequestRefused, InsufficientProductInventory, TypeInstance, decimal, item_by_product,
    product_inactive, type_instance,
};
use super::types;
use crate::models::attribute::AttributeOption;
use crate::models::checkout::{Cart, CartItem};
use crate::models::product::Product;
use crate::support::core;
use crate::support::translator::trans;

fn missing_options() -> laravel::Error {
    CartRequestRefused {
        message: trans("product::app.checkout.cart.missing-options", &[]),
    }
    .into()
}

/// `isset($options['selected_configurable_option'])`.
fn selected_option(options: &Value) -> Option<&Value> {
    options
        .get("selected_configurable_option")
        .filter(|value| !value.is_null())
}

/// `(int) $data['selected_configurable_option']`.
fn selected_option_id(data: &Map<String, Value>) -> i64 {
    data.get("selected_configurable_option")
        .and_then(to_number)
        .map_or(0, |id| id as i64)
}

/// Port of `Configurable::getChildrenIds`: the ids of the product's variants.
async fn children_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    Ok(Product::query()
        .filter(Product::parent_id.eq(product.id))
        .get()
        .await?
        .into_iter()
        .map(|variant| variant.id)
        .collect())
}

/// Port of `Configurable::prepareForCart`: the configurable's line, priced and weighed as the
/// chosen variant, followed by the variant's line.
pub async fn prepare_configurable(
    configurable: &TypeInstance,
    cart: &Cart,
    data: Value,
) -> laravel::Result<Vec<Value>> {
    let mut data = match data {
        Value::Object(map) => map,
        _ => Map::new(),
    };

    let quantity = data.get("quantity").and_then(to_number).map_or(1, |qty| qty as i32);
    data.insert("quantity".into(), json!(configurable.handle_quantity(quantity)));

    if data.get("selected_configurable_option").is_none_or(is_empty) {
        return Err(missing_options());
    }

    // `getQtyRequest($data)`.
    if let Some(item) = item_by_product(cart, &Value::Object(data.clone())).await? {
        let quantity = data["quantity"].as_i64().unwrap_or(1) + i64::from(item.quantity);
        data.insert("quantity".into(), json!(quantity));
    }

    let child_id = selected_option_id(&data);

    let Some(child_id) = u32::try_from(child_id).ok().filter(|id| *id != 0) else {
        return Err(missing_options());
    };

    if !children_ids(&configurable.product).await?.contains(&child_id) {
        return Err(missing_options());
    }

    let child = Product::find_or_fail(child_id).await?;
    let child_instance = type_instance(&child);
    let child_data = child_instance.data().await?;

    // Bagisto prices a withdrawn variant here and only drops its line when the cart is read again.
    if is_empty(&child_data.value("status")) {
        return Err(CartRequestRefused {
            message: trans("shop::app.checkout.cart.inactive-add", &[]),
        }
        .into());
    }

    let quantity = data["quantity"].as_i64().unwrap_or(1);

    if !types::have_sufficient_quantity(&child_data, i32::try_from(quantity).unwrap_or(i32::MAX)) {
        return Err(InsufficientProductInventory {
            message: trans("product::app.checkout.cart.inventory-warning", &[]),
        }
        .into());
    }

    let price = child_instance.final_price(None).await?;
    let converted_price = core::load().await?.convert_price(price, None).await?;
    let weight = child_data.value("weight");
    let weight_number = to_number(&weight).unwrap_or(0.0);
    let quantity = quantity as f64;

    let parent = configurable.data().await?;

    Ok(vec![
        json!({
            "product_id": configurable.product.id,
            "sku": configurable.product.sku,
            "name": parent.value("name"),
            "type": configurable.product.r#type,
            "quantity": data["quantity"],
            "price": converted_price,
            "price_incl_tax": converted_price,
            "base_price": price,
            "base_price_incl_tax": price,
            "total": converted_price * quantity,
            "total_incl_tax": converted_price * quantity,
            "base_total": price * quantity,
            "base_total_incl_tax": price * quantity,
            "weight": weight,
            "total_weight": weight_number * quantity,
            "base_total_weight": weight_number * quantity,
            "additional": configurable_additional_options(&configurable.product, Value::Object(data)).await?,
        }),
        json!({
            "parent_id": configurable.product.id,
            "product_id": child_id,
            "sku": child.sku,
            "name": child_data.value("name"),
            "type": child.r#type,
            "additional": {
                "product_id": child_id,
                "parent_id": configurable.product.id,
            },
        }),
    ])
}

/// Port of `Configurable::compareOptions`: the same configurable with the same variant chosen,
/// compared strictly as PHP's `===` does.
pub fn compare_configurable_options(product_id: u32, options1: &Value, options2: &Value) -> bool {
    if options2.get("product_id").and_then(to_number) != Some(f64::from(product_id)) {
        return false;
    }

    match (selected_option(options1), selected_option(options2)) {
        (Some(first), Some(second)) => first == second,
        _ => false,
    }
}

/// Port of `Configurable::getAdditionalOptions`: the request, with the option of each super
/// attribute the chosen variant has.
pub async fn configurable_additional_options(product: &Product, mut data: Value) -> laravel::Result<Value> {
    let child_id = data
        .get("selected_configurable_option")
        .and_then(to_number)
        .map_or(0, |id| id as u32);
    let child = Product::find_or_fail(child_id).await?;
    let child_data = type_instance(&child).data().await?;

    let mut attributes = match data.get("attributes") {
        Some(Value::Object(attributes)) => attributes.clone(),
        _ => Map::new(),
    };

    for attribute in super_attributes_of(product).await? {
        let option_id = to_number(&child_data.value(&attribute.code)).map_or(0, |id| id as u32);

        let option = AttributeOption::query()
            .filter(AttributeOption::attribute_id.eq(attribute.id))
            .filter(AttributeOption::id.eq(option_id))
            .first_or_fail()
            .await?;

        let attribute_name = match attribute_name(&attribute).await? {
            Some(name) if !name.is_empty() => Some(name),
            _ => Some(attribute.admin_name.clone()),
        };

        let option_label = match option_label(&option).await? {
            Some(label) if !label.is_empty() => Some(label),
            _ => option.admin_name.clone(),
        };

        attributes.insert(
            attribute.code.clone(),
            json!({
                "attribute_name": attribute_name,
                "option_id": option.id,
                "option_label": option_label,
            }),
        );
    }

    data["attributes"] = Value::Object(attributes);

    Ok(data)
}

/// Resolve the stored child, never the parent's minimum price or another available size.
pub(crate) async fn variant_price(item: &CartItem) -> laravel::Result<Option<laravel::numeric::Decimal>> {
    if product_inactive(item).await? {
        return Ok(None);
    }
    let children = CartItem::query()
        .filter(CartItem::parent_id.eq(item.id) & CartItem::cart_id.eq(item.cart_id))
        .get()
        .await?;
    let [child] = children.as_slice() else { return Ok(None) };
    if item.additional.as_ref().and_then(selected_option).and_then(to_number) != Some(f64::from(child.product_id)) {
        return Ok(None);
    }
    let Some(product) = Product::find(child.product_id)
        .await?
        .filter(|p| p.parent_id == Some(item.product_id))
    else {
        return Ok(None);
    };
    let data = type_instance(&product).data().await?;
    let (channel, group) = types::current_pricing().await?;
    let quantity = i32::try_from(item.quantity).unwrap_or(i32::MAX);
    if !data.flag("status")
        || !data.is_available_in_channel(Some(channel))
        || !types::have_sufficient_quantity(&data, quantity)
    {
        return Ok(None);
    }
    Ok(Some(item.custom_price.clone().unwrap_or_else(|| {
        decimal(types::PriceIndexer::new(channel, group).minimal_price(&data, Some(quantity))).round(4)
    })))
}

/// Port of `Configurable::validateCartItem`: reprices the line at its variant's final price.
pub async fn validate_configurable_item(item: &CartItem) -> laravel::Result<CartItemValidationResult> {
    let Some(base) = variant_price(item).await? else {
        return Ok(CartItemValidationResult {
            item_inactive: true,
            ..Default::default()
        });
    };
    let validation = CartItemValidationResult::default();
    let base_price = crate::checkout::float(&base);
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
