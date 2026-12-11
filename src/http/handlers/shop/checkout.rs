//! `Webkul\Shop\Http\Controllers\CartController` and `OnepageController`: the cart page, the
//! checkout page and the page an order is confirmed on.

use crate::support::views::composed as view;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::input;
use crate::checkout::events::CheckoutLoading;
use crate::http::auth::customer as auth;
use crate::http::cart::cart;
use crate::models::sales::Order;
use crate::support::core::{self, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;
use crate::support::views;

/// `core()->getConfigData('sales.checkout.shopping_cart.cart_page')`, else `abort(404)`.
async fn abort_without_cart_page() -> laravel::Result<()> {
    let core = core::load().await?;

    if !is_truthy(&core.config_data("sales.checkout.shopping_cart.cart_page")) {
        return Err(laravel::abort(404));
    }

    Ok(())
}

/// `shop.checkout.cart.index`.
pub async fn cart_index() -> laravel::Result<Response> {
    abort_without_cart_page().await?;

    views::cart::share_errors(&*cart().await).await?;

    Ok(view("shop.checkout.cart.index", ()).into_response())
}

/// `OnepageController::redirectToSignIn`: the checkout, with its buy now token, kept for after
/// signing in.
fn redirect_to_sign_in(session: &Session) -> laravel::Result<Response> {
    let input = input();

    let mut params = Vec::new();
    if let Some(buy_now) = input.get("buy_now") {
        params.push(routes::Param::Named("buy_now".into(), core::config::display(buy_now)));
    }

    session.put("shop.url.intended", routes::url("shop.checkout.onepage.index", params)?);

    Ok(routes::redirect("shop.customer.session.index")?.into_response())
}

/// `shop.checkout.onepage.index`: the checkout of the cart, once the shopper may check out.
pub async fn onepage_index(session: Session) -> laravel::Result<Response> {
    abort_without_cart_page().await?;

    CheckoutLoading.dispatch().await?;

    let core = core::load().await?;
    let customer = auth::user(&session).await?;

    if customer.is_none() && !is_truthy(&core.config_data("sales.checkout.shopping_cart.allow_guest_checkout")) {
        return redirect_to_sign_in(&session);
    }

    if customer.as_ref().is_some_and(|customer| customer.is_suspended != 0) {
        session.flash(
            "warning",
            trans("shop::app.checkout.cart.suspended-account-message", &[]),
        );

        return Ok(routes::redirect("shop.checkout.cart.index")?.into_response());
    }

    let cart = cart().await;

    if cart.has_error().await? {
        return Ok(routes::redirect("shop.checkout.cart.index")?.into_response());
    }

    let model = cart.get_cart().await?;

    if let Some(model) = model.as_ref().filter(|model| model.is_buy_now.unwrap_or_default())
        && let Some(order) = Order::query()
            .filter(Order::cart_id.eq(Some(model.id as i32)))
            .first()
            .await?
    {
        session.flash("order_id", order.id);

        return Ok(routes::redirect("shop.checkout.onepage.success")?.into_response());
    }

    if cart.requires_sign_in_to_checkout(customer.is_some()).await? {
        return redirect_to_sign_in(&session);
    }

    Ok(view("shop.checkout.onepage.index", json!({ "cart": model })).into_response())
}

/// `shop.checkout.onepage.success`: the order the session flashed, with a Magic AI message while
/// that feature is on.
pub async fn onepage_success(session: Session) -> laravel::Result<Response> {
    let order_id = session.get::<Value>("order_id").and_then(|id| match id {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    });

    let order = match order_id.and_then(|id| u32::try_from(id).ok()) {
        Some(id) => Order::find(id).await?,
        None => None,
    };

    let Some(order) = order else {
        return Ok(routes::redirect("shop.checkout.cart.index")?.into_response());
    };

    let core = core::load().await?;

    let mut order_data = serde_json::to_value(&order)?;

    if is_truthy(&core.config_data("magic_ai.general.settings.enabled"))
        && is_truthy(&core.config_data("magic_ai.storefront_features.checkout_message.enabled"))
        && let Ok(message) = crate::magic_ai::checkout_message(&order).await
    {
        order_data["checkout_message"] = json!(message);
    }

    Ok(view("shop.checkout.success", json!({ "order": order_data })).into_response())
}
