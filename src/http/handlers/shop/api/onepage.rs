//! `Webkul\Shop\Http\Controllers\API\OnepageController`: the checkout's steps.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::{input, json, json_resource};
use crate::cart_rule::CouponUsageLimitExceeded;
use crate::checkout::cart::{Cart, buy_now_token};
use crate::http::auth::customer as auth;
use crate::http::cart::cart;
use crate::http::validation::validate;
use crate::payment::gateways;
use crate::payment::methods as payment;
use crate::sales::{order_creation, transformers};
use crate::shipping;
use crate::shop::resources::cart::cart_resource;
use crate::support::core::{self, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;

/// `shop.checkout.onepage.summary`: `new CartResource(Cart::getCart())`.
pub async fn summary() -> laravel::Result<Response> {
    let data = match cart().await.get_cart().await? {
        Some(model) => cart_resource(&model).await?,
        None => Value::Null,
    };

    Ok(json_resource(json!({ "data": data })))
}

/// `CartAddressRequest::rules`: the billing address, and the shipping address of a cart that
/// ships unless the billing address is used for shipping.
pub async fn cart_address_rules(input: &Value, cart: &Cart) -> laravel::Result<Vec<(String, String)>> {
    let mut rules = Vec::new();

    if input.get("billing").is_some() {
        address_rules(&mut rules, "billing").await?;
    }

    let use_for_shipping = input
        .get("billing")
        .and_then(|billing| billing.get("use_for_shipping"))
        .is_some_and(is_truthy);

    if !use_for_shipping
        && let Some(model) = cart.get_cart().await?
        && model.have_stockable_items().await?
    {
        address_rules(&mut rules, "shipping").await?;
    }

    Ok(rules)
}

/// `CartAddressRequest::mergeAddressRules`.
async fn address_rules(rules: &mut Vec<(String, String)>, address_type: &str) -> laravel::Result<()> {
    let core = core::load().await?;
    let required = |field: &str| is_truthy(&core.config_data(&format!("customer.address.requirements.{field}")));

    let mut add = |field: &str, rule: String| rules.push((format!("{address_type}.{field}"), rule));

    add("company_name", "nullable|max:255".into());
    add("first_name", "required|max:255".into());
    add("last_name", "required|max:255".into());
    add("email", "required|max:255".into());
    add("address", "required|array|min:1|address_lines".into());
    add("city", "required|max:255".into());
    add(
        "country",
        if required("country") { "required" } else { "nullable" }.into(),
    );
    add(
        "state",
        format!(
            "{}|max:255|state_belongs_to_country:{address_type}.country",
            if required("state") { "required" } else { "nullable" }
        ),
    );
    add(
        "postcode",
        if required("postcode") {
            "required|max:255|postcode".into()
        } else {
            "max:255|postcode".into()
        },
    );
    add("phone", "required|max:255|phone_number".into());

    if address_type == "billing" {
        add("vat_id", "max:255|vat_id:billing.country".into());
    }

    Ok(())
}

/// Validates the input against owned `(attribute, rules)` pairs.
pub async fn validate_owned(input: &Value, rules: &[(String, String)]) -> laravel::Result<()> {
    let rules: Vec<(&str, &str)> = rules
        .iter()
        .map(|(attribute, rule)| (attribute.as_str(), rule.as_str()))
        .collect();

    validate(input, &rules).await
}

/// `shop.checkout.onepage.addresses.store`.
pub async fn store_address(session: Session) -> laravel::Result<Response> {
    let cart = cart().await;
    let input = input();

    validate_owned(&input, &cart_address_rules(&input, &cart).await?).await?;

    if cart.requires_sign_in_to_checkout(auth::check(&session).await?).await? {
        return redirect_to_sign_in(&session, &input);
    }

    if cart.has_error().await? {
        return redirect_to_cart();
    }

    cart.save_addresses(input.clone()).await?;

    cart.collect_totals().await?;

    let have_stockable_items = match cart.get_cart().await? {
        Some(model) => model.have_stockable_items().await?,
        None => false,
    };

    if have_stockable_items {
        let Some(rates) = shipping::collect_rates(&cart).await? else {
            return redirect_to_cart();
        };

        return Ok(json_resource(json!({
            "redirect": false,
            "data": { "shippingMethods": shipping_methods(&rates).await? },
        })));
    }

    Ok(json_resource(json!({
        "redirect": false,
        "data": payment::get_supported_payment_methods(&cart).await?,
    })))
}

/// `Shipping::collectRates()['shippingMethods']`: each carrier's title and rates, keyed by
/// carrier, each rate with its `base_formatted_price`.
pub async fn shipping_methods(rates: &shipping::CollectedRates) -> laravel::Result<Value> {
    let core = core::load().await?;
    let mut methods = serde_json::Map::new();

    for (carrier, carrier_rates) in &rates.shipping_methods {
        let mut rate_values = Vec::new();
        for rate in &carrier_rates.rates {
            let mut value = serde_json::to_value(rate)?;
            value["base_formatted_price"] = json!(core.currency(rate.base_price.unwrap_or_default()).await?);
            rate_values.push(value);
        }

        methods.insert(
            carrier.clone(),
            json!({ "carrier_title": carrier_rates.carrier_title, "rates": rate_values }),
        );
    }

    Ok(Value::Object(methods))
}

/// `shop.checkout.onepage.shipping_methods.store`.
pub async fn store_shipping_method() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("shipping_method", "required")]).await?;

    let cart = cart().await;
    let shipping_method = core::config::display(&input["shipping_method"]);

    if cart.has_error().await?
        || !is_truthy(&input["shipping_method"])
        || !cart.save_shipping_method(&shipping_method).await?
    {
        return Ok(json(
            StatusCode::FORBIDDEN,
            json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? }),
        ));
    }

    cart.collect_totals().await?;

    Ok(json(
        StatusCode::OK,
        payment::get_supported_payment_methods(&cart).await?,
    ))
}

/// `shop.checkout.onepage.payment_methods.store`.
pub async fn store_payment_method() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("payment", "required")]).await?;

    let cart = cart().await;
    let method = input["payment"].get("method").and_then(Value::as_str);

    if cart.has_error().await?
        || !is_truthy(&input["payment"])
        || !is_payment_method_available(&cart, method).await?
        || cart.save_payment_method(&input["payment"]).await?.is_none()
    {
        return Ok(json(
            StatusCode::FORBIDDEN,
            json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? }),
        ));
    }

    cart.collect_totals().await?;

    let data = match cart.get_cart().await? {
        Some(model) => cart_resource(&model).await?,
        None => Value::Null,
    };

    Ok(json(StatusCode::OK, json!({ "cart": data })))
}

/// `shop.checkout.onepage.orders.store`.
pub async fn store_order(session: Session) -> laravel::Result<Response> {
    let cart = cart().await;
    let input = input();

    if cart.has_error().await? {
        return redirect_to_cart();
    }

    if cart.requires_sign_in_to_checkout(auth::check(&session).await?).await? {
        return redirect_to_sign_in(&session, &input);
    }

    cart.collect_totals().await?;

    if let Err(error) = validate_order(&session, &cart).await {
        if error.downcast_ref::<laravel::validation::InvalidInput>().is_some() {
            return Err(error);
        }

        return Ok(json(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({ "message": error.to_string() }),
        ));
    }

    let Some(model) = cart.get_cart().await? else {
        return redirect_to_cart();
    };

    if !crate::models::sales::Order::query()
        .filter(crate::models::sales::Order::cart_id.eq(model.id as i32))
        .exists()
        .await?
    {
        let requested_locale = crate::support::core::current().requested_locale_code();
        let locale = input
            .get("document_locale")
            .or_else(|| input["orderData"].get("document_locale"))
            .and_then(Value::as_str)
            .unwrap_or(&requested_locale);
        let accepted = input
            .get("accepted_document_versions")
            .or_else(|| input["orderData"].get("accepted_document_versions"));
        crate::cms::documents::prepare_cart(&model, locale, accepted).await?;
    }
    if let Some(payment) = model.payment().first().await?
        && let Some(gateway) = gateways::find(&payment.method)
    {
        return place_order_for_gateway(&cart, &model, gateway.as_ref(), input["orderData"].clone()).await;
    }

    if model.is_buy_now == Some(true)
        && let Some(order) = crate::models::sales::Order::query()
            .filter(crate::models::sales::Order::cart_id.eq(model.id as i32))
            .first()
            .await?
    {
        session.flash("order_id", order.id);

        return Ok(json_resource(json!({
            "redirect": true,
            "redirect_url": routes::url("shop.checkout.onepage.success", vec![])?,
        })));
    }

    if let Some(redirect_url) = payment::get_redirect_url(&model).await? {
        return Ok(json_resource(json!({
            "redirect": true,
            "redirect_url": with_buy_now(&redirect_url, &model)?,
        })));
    }

    let data = transformers::order_resource_with_payment_data(&model, input["orderData"].clone()).await?;

    let order = match order_creation::create(&data).await {
        Ok(order) => order,
        Err(error) if error.downcast_ref::<CouponUsageLimitExceeded>().is_some() => {
            cart.remove_coupon_code().await?;

            cart.collect_totals().await?;

            return Ok(json_resource(json!({
                "redirect": false,
                "message": trans("shop::app.checkout.coupon.usage-limit-exceeded", &[]),
            })));
        }
        Err(error) => return Err(error),
    };

    cart.deactivate_cart().await?;

    session.flash("order_id", order.id);

    Ok(json_resource(json!({
        "redirect": true,
        "redirect_url": routes::url("shop.checkout.onepage.success", vec![])?,
    })))
}

/// The order of a cart paid with a registered gateway, placed once: the cart's row stays locked
/// while its order is looked up, placed and handed to the gateway, so a repeated or concurrent
/// submission ends on the same order and payment. An order the cart already became through
/// another method is left to that method.
async fn place_order_for_gateway(
    cart: &Cart,
    model: &crate::models::checkout::Cart,
    gateway: &dyn gateways::Gateway,
    order_data: Value,
) -> laravel::Result<Response> {
    let placed = laravel::db::transaction(async |_| {
        crate::models::checkout::Cart::query()
            .filter(crate::models::checkout::Cart::id.eq(model.id))
            .lock_for_update()
            .first()
            .await?;

        let order = match crate::models::sales::Order::query()
            .filter(crate::models::sales::Order::cart_id.eq(model.id as i32))
            .first()
            .await?
        {
            Some(order) => {
                let paid_with = order.payment().first().await?.map(|payment| payment.method);

                if paid_with.as_deref() != Some(gateway.code()) {
                    return Ok(None);
                }

                order
            }
            None => {
                let data = transformers::order_resource_with_payment_data(model, order_data.clone()).await?;
                order_creation::create(&data).await?
            }
        };

        gateway.checkout_redirect(&order).await.map(Some)
    })
    .await;

    let redirect_url = match placed {
        Ok(Some(redirect_url)) => redirect_url,
        // The cart became an order through another method, which keeps it.
        Ok(None) => return redirect_to_cart(),
        Err(error) if error.downcast_ref::<CouponUsageLimitExceeded>().is_some() => {
            cart.remove_coupon_code().await?;

            cart.collect_totals().await?;

            return Ok(json_resource(json!({
                "redirect": false,
                "message": trans("shop::app.checkout.coupon.usage-limit-exceeded", &[]),
            })));
        }
        Err(error) => return Err(error),
    };

    cart.deactivate_cart().await?;

    Ok(json_resource(json!({
        "redirect": true,
        "redirect_url": with_buy_now(&redirect_url, model)?,
    })))
}

/// `OnepageController::validateOrder`: what keeps the cart from becoming an order.
async fn validate_order(session: &Session, cart: &Cart) -> laravel::Result<()> {
    let core = core::load().await?;
    let fail = |message: String| Err(laravel::Error::msg(message));

    let Some(model) = cart.get_cart().await? else {
        return fail(trans("shop::app.checkout.cart.index.empty-product", &[]));
    };

    let minimum_order_amount =
        crate::product::data::to_number(&core.config_data("sales.order_settings.minimum_order.minimum_order_amount"))
            .filter(|amount| *amount != 0.0)
            .unwrap_or(0.0);

    let customer = auth::user(session).await?;

    if customer.as_ref().is_some_and(|customer| customer.is_suspended != 0) {
        return fail(trans("shop::app.checkout.cart.suspended-account-message", &[]));
    }

    if customer.as_ref().is_some_and(|customer| customer.status == 0) {
        return fail(trans("shop::app.checkout.cart.inactive-account-message", &[]));
    }

    if !cart.have_minimum_order_amount().await? {
        return fail(trans(
            "shop::app.checkout.cart.minimum-order-message",
            &[("amount", &core.currency(minimum_order_amount).await?)],
        ));
    }

    let have_stockable_items = model.have_stockable_items().await?;

    if have_stockable_items && model.shipping_address().first().await?.is_none() {
        return fail(trans("shop::app.checkout.onepage.address.check-shipping-address", &[]));
    }

    if model.billing_address().first().await?.is_none() {
        return fail(trans("shop::app.checkout.onepage.address.check-billing-address", &[]));
    }

    if have_stockable_items && model.selected_shipping_rate().await?.is_none() {
        return fail(trans("shop::app.checkout.cart.specify-shipping-method", &[]));
    }

    let Some(payment) = model.payment().first().await? else {
        return fail(trans("shop::app.checkout.cart.specify-payment-method", &[]));
    };

    if payment.method == "paypal_smart_button" {
        return fail(trans("shop::app.checkout.cart.specify-payment-method", &[]));
    }

    if !is_payment_method_available(cart, Some(&payment.method)).await? {
        return fail(trans("shop::app.checkout.cart.specify-payment-method", &[]));
    }

    Ok(())
}

/// `OnepageController::withBuyNow`: a buy now cart's token carried onto the gateway's url.
fn with_buy_now(url: &str, cart: &crate::models::checkout::Cart) -> laravel::Result<String> {
    if cart.is_buy_now != Some(true) {
        return Ok(url.to_owned());
    }

    Ok(format!(
        "{url}{}buy_now={}",
        if url.contains('?') { '&' } else { '?' },
        routes::urlencode(&buy_now_token(cart.id)?)
    ))
}

/// `OnepageController::isPaymentMethodAvailable`: the method is one the cart may pay with.
async fn is_payment_method_available(cart: &Cart, method: Option<&str>) -> laravel::Result<bool> {
    let Some(method) = method.filter(|method| !method.is_empty()) else {
        return Ok(false);
    };

    Ok(payment::get_payment_methods(cart)
        .await?
        .iter()
        .any(|available| available["method"] == method))
}

/// `OnepageController::redirectToSignIn`: the checkout, with its buy now token, kept for after
/// signing in.
fn redirect_to_sign_in(session: &Session, input: &Value) -> laravel::Result<Response> {
    let mut params = Vec::new();
    if let Some(buy_now) = input.get("buy_now") {
        params.push(routes::Param::Named("buy_now".into(), core::config::display(buy_now)));
    }

    session.put("shop.url.intended", routes::url("shop.checkout.onepage.index", params)?);

    Ok(json_resource(json!({
        "redirect": true,
        "redirect_url": routes::url("shop.customer.session.index", vec![])?,
    })))
}

/// `['redirect' => true, 'redirect_url' => route('shop.checkout.cart.index')]`.
fn redirect_to_cart() -> laravel::Result<Response> {
    Ok(json_resource(json!({
        "redirect": true,
        "redirect_url": routes::url("shop.checkout.cart.index", vec![])?,
    })))
}
