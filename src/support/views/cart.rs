//! The `Cart` facade in templates: `Cart::getCart()` and `Cart::getErrors()`. Templates render
//! synchronously, so what they read of the request's cart is shared before the view renders.

use minijinja::value::Value;
use minijinja::{Error, ErrorKind};
use serde_json::json;

use crate::checkout::cart::Cart;
use crate::models::checkout::CartItem;

const CART_KEY: &str = "views.cart";
const ERRORS_KEY: &str = "views.cart_errors";

/// Shares the request's cart, with its `items`, for `Cart::getCart()`.
pub async fn share_cart(cart: &Cart) -> laravel::Result<()> {
    let value = match cart.get_cart().await? {
        Some(model) => {
            let items = model.items().order_by(CartItem::id).get().await?;
            let mut value = serde_json::to_value(&model)?;
            value["items"] = serde_json::to_value(items)?;
            value
        }
        None => serde_json::Value::Null,
    };

    laravel::context::add_hidden(CART_KEY, value);

    Ok(())
}

/// Shares `Cart::getErrors()` of the request's cart.
pub async fn share_errors(cart: &Cart) -> laravel::Result<()> {
    let errors = cart.get_errors().await?;

    laravel::context::add_hidden(ERRORS_KEY, json!(errors));

    Ok(())
}

/// `Cart::getCart()`: the cart, null without one.
pub fn cart_get_cart() -> Result<Value, Error> {
    let cart = laravel::context::get_hidden::<serde_json::Value>(CART_KEY).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            "Cart::getCart() needs the cart shared before rendering (views::cart::share_cart)",
        )
    })?;

    Ok(Value::from_serialize(cart))
}

/// `Cart::getErrors()`.
pub fn cart_get_errors() -> Result<Value, Error> {
    let errors = laravel::context::get_hidden::<serde_json::Value>(ERRORS_KEY).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            "Cart::getErrors() needs the errors shared before rendering (views::cart::share_errors)",
        )
    })?;

    Ok(Value::from_serialize(errors))
}
