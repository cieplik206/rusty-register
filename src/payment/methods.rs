//! Port of what checkout calls of `packages/Webkul/Payment/src/Payment.php` (the `Payment`
//! facade), over the methods packages register in [`super::gateways`]. The core has no method of
//! its own: see [`super`].

use serde_json::{Value, json};

use crate::checkout::cart::Cart;
use crate::models::checkout::Cart as CartModel;
use crate::models::product::Product;
use crate::product::types;

/// `Payment::getSupportedPaymentMethods()`: `['payment_methods' => getPaymentMethods()]`.
pub async fn get_supported_payment_methods(cart: &Cart) -> laravel::Result<Value> {
    Ok(json!({ "payment_methods": get_payment_methods(cart).await? }))
}

/// `Payment::getPaymentMethods()`: each registered method available for the cart, by its sort
/// order.
pub async fn get_payment_methods(cart: &Cart) -> laravel::Result<Vec<Value>> {
    super::available_methods(cart).await
}

/// `Payment::getAdditionalDetails($code)`: the title and value of the instructions the method's
/// metadata points at.
pub async fn get_additional_details(code: &str) -> laravel::Result<Option<(String, String)>> {
    let details = super::additional_details(code).await?;

    Ok(match (details["title"].as_str(), details.get("value")) {
        (Some(title), Some(value)) => Some((title.to_owned(), crate::support::core::config::display(value))),
        _ => None,
    })
}

/// Port of `Webkul\Checkout\Models\Cart::hasOnlyStockableItems`, which a method paid on delivery
/// checks the cart with.
pub async fn has_only_stockable_items(cart: &CartModel) -> laravel::Result<bool> {
    for item in cart.items().get().await? {
        let Some(product) = Product::find(item.product_id).await? else {
            return Ok(false);
        };
        if !types::is_stockable(&product.r#type) {
            return Ok(false);
        }
    }

    Ok(true)
}
