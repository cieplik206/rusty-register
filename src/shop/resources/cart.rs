//! Port of `Webkul\Shop\Http\Resources\CartResource`, `CartItemResource` and `AddressResource`.

use serde_json::{Map, Value, json};

use crate::checkout::cart::UnsavedCartAddress;
use crate::checkout::quote::{Delivery, Quote};
use crate::checkout::{float, float_or_zero};
use crate::models::checkout::CartShippingRate;
use crate::models::checkout::{Cart, CartAddress, CartItem};
use crate::models::product::Product;
use crate::product::helpers::product_image;
use crate::product::types;
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::php;
use crate::support::translator::trans;
use crate::tax;
use sha2::{Digest, Sha256};

/// A decimal amount as the cart holds it once its totals were collected: a PHP float.
fn amount(value: f64) -> Value {
    json!(value)
}

fn variant_id(item: &CartItem) -> Option<u32> {
    if item.r#type.as_deref() != Some("configurable") {
        return None;
    }
    let value = item.additional.as_ref()?.get("selected_configurable_option")?;
    display(value).parse().ok()
}

/// `new CartResource($cart)`.
pub async fn cart_resource(cart: &Cart) -> laravel::Result<Value> {
    cart_resource_with(cart, None).await
}

/// `new CartResource($cart)` of a cart whose address relations were set to an unsaved address.
pub async fn cart_resource_with(cart: &Cart, unsaved_address: Option<&UnsavedCartAddress>) -> laravel::Result<Value> {
    let items = cart.items().order_by(CartItem::id).get().await?;
    let rate = cart.selected_shipping_rate().await?;
    render(cart, &items, rate.as_ref(), unsaved_address).await
}

pub async fn quote_resource(quote: &Quote, address: Option<&UnsavedCartAddress>) -> laravel::Result<Value> {
    let selected = quote.selected();
    let mut value = render(&quote.cart, &quote.items, selected.map(|o| &o.rate), address).await?;
    value["have_stockable_items"] = json!(quote.delivery != Delivery::NotRequired);
    value["delivery_state"] = json!(quote.delivery);
    value["charge_is_current"] = json!(selected.is_some() || quote.delivery == Delivery::NotRequired);
    value["suggested_method"] = json!(quote.suggested().map(|o| &o.rate.method));
    value["shipping_charge"] = json!(selected.and_then(|o| o.charge.to_f64()));
    value["formatted_shipping_charge"] = json!(selected.map(|o| core::current().format_price(o.charge.to_f64(), None)));
    Ok(value)
}

async fn render(
    cart: &Cart,
    items: &[CartItem],
    selected_shipping_rate: Option<&CartShippingRate>,
    unsaved_address: Option<&UnsavedCartAddress>,
) -> laravel::Result<Value> {
    let core = core::load().await?;
    let billing_address = cart.billing_address().first().await?;
    let shipping_address = cart.shipping_address().first().await?;
    let payment = cart.payment().first().await?;

    let subject = json!({
        "items": items.iter().map(serde_json::to_value).collect::<Result<Vec<_>, _>>()?,
        "selected_shipping_rate": selected_shipping_rate.as_ref().map(serde_json::to_value).transpose()?,
    });

    let mut taxes = Map::new();
    for (rate, tax_amount) in tax::get_tax_rates_with_amount(&subject, true).await? {
        taxes.insert(rate, Value::String(core.currency(tax_amount).await?));
    }
    let taxes = if taxes.is_empty() {
        json!([])
    } else {
        Value::Object(taxes)
    };

    let mut breakdown = Vec::new();
    if is_truthy(&core.config_data("sales.taxes.shopping_cart.show_tax_breakdown")) {
        for (rate, data) in tax::get_tax_breakdown(&subject, true).await? {
            let mut breakdown_items = Vec::new();
            for item in data.items {
                let name = if item.name.is_empty() {
                    trans("shop::app.checkout.cart.summary.delivery-charges", &[])
                } else {
                    item.name
                };
                breakdown_items.push(json!({
                    "name": name,
                    "tax_amount": core.currency(item.tax_amount).await?,
                    "taxable_amount": core.currency(item.taxable_amount).await?,
                }));
            }
            breakdown.push(json!({
                "rate": rate,
                "tax_amount": core.currency(data.tax_amount).await?,
                "items": breakdown_items,
            }));
        }
    }

    let tax_total = float_or_zero(cart.tax_total.as_ref());
    let sub_total_incl_tax = float(&cart.sub_total_incl_tax);
    let sub_total = float_or_zero(cart.sub_total.as_ref());
    let discount_amount = float_or_zero(cart.discount_amount.as_ref());
    let items_discount: f64 = items.iter().map(|item| float(&item.discount_amount)).sum();
    let shipping_discount = selected_shipping_rate
        .as_ref()
        .map_or(0.0, |rate| float(&rate.discount_amount));
    let shipping_amount = float(&cart.shipping_amount);
    let shipping_amount_incl_tax = float(&cart.shipping_amount_incl_tax);
    let grand_total = float_or_zero(cart.grand_total.as_ref());

    let mut item_resources = Vec::new();
    for item in items {
        item_resources.push(cart_item_resource(item).await?);
    }

    let payment_method = payment.as_ref().map(|payment| payment.method.clone());
    // The configured title, else the one the payment was saved with (the title checkout listed).
    let payment_method_title = match &payment {
        Some(payment) => json!(crate::payment::display_title(
            &core,
            &payment.method,
            payment.method_title.as_deref()
        )),
        None => Value::Null,
    };

    let lines: Vec<_> = items
        .iter()
        .map(|item| {
            json!([
                item.id,
                item.product_id,
                variant_id(item),
                item.quantity,
                item.price_incl_tax.normalized(),
                item.tax_percent.as_ref().map(|rate| rate.normalized()),
                item.tax_amount.as_ref().map(|amount| amount.normalized()),
                item.total_incl_tax.normalized(),
                item.discount_amount.normalized()
            ])
        })
        .collect();
    let selection = crate::shipping::registry::selection(
        cart.shipping_method.as_deref(),
        shipping_address
            .as_ref()
            .and_then(|a| a.additional.as_ref())
            .unwrap_or(&Value::Null),
    );
    let selection_id = selection.as_ref().and_then(|(_, choice)| choice.id.as_deref());
    let destination = |address: &CartAddress| {
        json!([
            address.id,
            address.address,
            address.city,
            address.country,
            address.state,
            address.postcode,
            address.first_name,
            address.last_name,
            address.phone,
            address.email
        ])
    };
    let snapshot = json!([
        cart.id,
        cart.customer_id,
        cart.channel_id,
        core.current_channel_code(),
        cart.cart_currency_code,
        cart.shipping_method,
        selection_id,
        payment_method,
        cart.coupon_code,
        lines,
        sub_total,
        sub_total_incl_tax,
        shipping_amount_incl_tax,
        discount_amount,
        tax_total,
        grand_total,
        address_resource(billing_address.as_ref()),
        shipping_address.as_ref().map(destination)
    ]);
    let version = hex::encode(Sha256::digest(serde_json::to_vec(&snapshot)?));
    Ok(json!({
        "quote_version": version,
        "delivery_selection": selection_id,
        "delivery_complete": selection.is_none() || selection_id.is_some(),
        "cart_currency_code": cart.cart_currency_code,
        "charge_is_current": selected_shipping_rate.is_some() || !cart.have_stockable_items().await?,
        "formatted_shipping_charge": selected_shipping_rate.map(|r| core.format_price((&r.price_incl_tax - &r.discount_amount).to_f64(),None)),
        "id": cart.id,
        "is_guest": cart.is_guest,
        "customer_id": cart.customer_id,
        "items_count": cart.items_count,
        "items_qty": cart.items_qty.as_ref().map(|qty| quantity(float(qty))),
        "applied_taxes": taxes,
        "applied_taxes_breakdown": breakdown,
        "tax_total": amount(tax_total),
        "formatted_tax_total": core.format_price(Some(tax_total), None),
        "sub_total_incl_tax": amount(sub_total_incl_tax),
        "sub_total": amount(sub_total),
        "formatted_sub_total_incl_tax": core.format_price(Some(sub_total_incl_tax), None),
        "formatted_sub_total": core.format_price(Some(sub_total), None),
        "coupon_code": cart.coupon_code,
        "discount_amount": amount(discount_amount),
        "formatted_discount_amount": core.format_price(Some(discount_amount), None),
        "items_discount_amount": amount(items_discount),
        "formatted_items_discount_amount": core.format_price(Some(items_discount), None),
        "shipping_discount_amount": amount(shipping_discount),
        "formatted_shipping_discount_amount": core.format_price(Some(shipping_discount), None),
        "shipping_method": cart.shipping_method,
        "shipping_amount": amount(shipping_amount),
        "formatted_shipping_amount": core.format_price(Some(shipping_amount), None),
        "shipping_amount_incl_tax": amount(shipping_amount_incl_tax),
        "formatted_shipping_amount_incl_tax": core.format_price(Some(shipping_amount_incl_tax), None),
        "grand_total": amount(grand_total),
        "formatted_grand_total": core.format_price(Some(grand_total), None),
        "items": item_resources,
        "billing_address": match unsaved_address {
            Some(address) => unsaved_address_resource(address),
            None => address_resource(billing_address.as_ref()),
        },
        "shipping_address": match unsaved_address {
            Some(address) => unsaved_address_resource(address),
            None => address_resource(shipping_address.as_ref()),
        },
        "have_stockable_items": cart.have_stockable_items().await?,
        "payment_method": payment_method,
        "payment_method_title": payment_method_title,
    }))
}

/// A quantity summed from the items: an integer.
fn quantity(value: f64) -> Value {
    if value.fract() == 0.0 {
        json!(value as i64)
    } else {
        json!(value)
    }
}

/// `new CartItemResource($item)`.
pub async fn cart_item_resource(item: &CartItem) -> laravel::Result<Value> {
    let core = core::load().await?;
    let product = Product::find(item.product_id).await?;

    let price = float(&item.price);
    let price_incl_tax = float(&item.price_incl_tax);
    let total = float(&item.total);
    let total_incl_tax = float(&item.total_incl_tax);
    let discount_amount = float(&item.discount_amount);

    let base_image = match &product {
        Some(product) => Value::Object(base_image(item, product).await?),
        None => Value::Null,
    };
    let url_key = match &product {
        Some(product) => product.attribute_value("url_key").await?,
        None => Value::Null,
    };

    Ok(json!({
        "id": item.id,
        "variant_id": variant_id(item),
        "quantity": item.quantity,
        "type": item.r#type,
        "name": item.name,
        "price": amount(price),
        "formatted_price": core.format_price(Some(price), None),
        "price_incl_tax": amount(price_incl_tax),
        "formatted_price_incl_tax": core.format_price(Some(price_incl_tax), None),
        "total": amount(total),
        "formatted_total": core.format_price(Some(total), None),
        "total_incl_tax": amount(total_incl_tax),
        "formatted_total_incl_tax": core.format_price(Some(total_incl_tax), None),
        "discount_amount": amount(discount_amount),
        "formatted_discount_amount": core.format_price(Some(discount_amount), None),
        "base_image": base_image,
        "product_url_key": url_key,
        "options": format_additional_attributes(item).await?,
        "can_change_qty": product.as_ref().is_some_and(|product| types::show_quantity_box(&product.r#type)),
    }))
}

/// `$item->getTypeInstance()->getBaseImage($item)`: a configurable line shows its chosen variant
/// when the variant has images of its own.
async fn base_image(item: &CartItem, product: &Product) -> laravel::Result<Map<String, Value>> {
    if product.r#type == "configurable"
        && let Some(child) = CartItem::query()
            .filter(CartItem::parent_id.eq(item.id))
            .first()
            .await?
        && let Some(child_product) = Product::find(child.product_id).await?
    {
        let images = crate::models::product::ProductImage::query()
            .filter(crate::models::product::ProductImage::product_id.eq(child_product.id))
            .count()
            .await?;
        if images > 0 {
            return product_image::get_product_base_image(&child_product).await;
        }
    }

    product_image::get_product_base_image(product).await
}

/// `CartItemResource::formatAdditionalAttributes`: the line's chosen options, a file option with
/// its name and url.
async fn format_additional_attributes(item: &CartItem) -> laravel::Result<Value> {
    let attributes = item
        .additional
        .as_ref()
        .and_then(|additional| additional.get("attributes"))
        .cloned()
        .unwrap_or(Value::Null);

    let attributes: Vec<Value> = match attributes {
        Value::Array(items) => items,
        Value::Object(map) => map.into_iter().map(|(_, value)| value).collect(),
        _ => return Ok(json!([])),
    };

    let mut formatted = Vec::new();
    for mut attribute in attributes {
        if attribute.get("attribute_type").and_then(Value::as_str) == Some("file") {
            let label = display(&attribute["option_label"]);
            attribute["file_name"] = json!(php::basename(&label));
            attribute["file_url"] = json!(laravel::storage::url(&label).await?);
        }
        formatted.push(attribute);
    }

    Ok(Value::Array(formatted))
}

/// `new AddressResource($address)`, `null` when there is no address (Laravel drops a resource of
/// nothing to `null`).
/// `new AddressResource($address)` of an unsaved `CartAddress` filled with the destination alone:
/// its `address_type` the model's default, `address` the split of nothing.
fn unsaved_address_resource(address: &UnsavedCartAddress) -> Value {
    json!({
        "id": null,
        "address_type": CartAddress::ADDRESS_TYPE_BILLING,
        "parent_address_id": null,
        "customer_id": null,
        "cart_id": address.cart_id,
        "order_id": null,
        "first_name": null,
        "last_name": null,
        "gender": null,
        "company_name": null,
        "address": [""],
        "city": null,
        "state": address.state,
        "country": address.country,
        "postcode": address.postcode,
        "email": null,
        "phone": null,
        "vat_id": null,
        "default_address": null,
        "use_for_shipping": null,
        "additional": null,
    })
}

pub fn address_resource(address: Option<&CartAddress>) -> Value {
    let Some(address) = address else {
        return Value::Null;
    };

    json!({
        "id": address.id,
        "address_type": address.address_type,
        "parent_address_id": address.parent_address_id,
        "customer_id": address.customer_id,
        "cart_id": address.cart_id,
        "order_id": address.order_id,
        "first_name": address.first_name,
        "last_name": address.last_name,
        "gender": address.gender,
        "company_name": address.company_name,
        "address": address.address.split('\n').collect::<Vec<_>>(),
        "city": address.city,
        "state": address.state,
        "country": address.country,
        "postcode": address.postcode,
        "email": address.email,
        "phone": address.phone,
        "vat_id": address.vat_id,
        "default_address": address.default_address,
        "use_for_shipping": address.use_for_shipping,
        "additional": address.additional,
    })
}
