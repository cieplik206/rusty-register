//! `Webkul\Shop\Http\Controllers\API\OnepageController`: the checkout's steps.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::{input, json, json_resource};
use crate::cart_rule::CouponUsageLimitExceeded;
use crate::checkout::cart::{Cart, buy_now_token};
use crate::http::auth::customer as auth;
use crate::http::cart::cart;
use crate::http::validation::validate;
use crate::payment::{self, gateways};
use crate::sales::{order_creation, reservations, transformers};
use crate::shipping;
use crate::shop::resources::cart::quote_resource;
use crate::support::core::{self, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;

/// `shop.checkout.onepage.summary`: `new CartResource(Cart::getCart())`.
pub async fn summary() -> laravel::Result<Response> {
    let data = match cart().await.quote().await? {
        Some(quote) => quote_resource(&quote, None).await?,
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

async fn lock_checkout(cart: &Cart) -> laravel::Result<crate::models::checkout::Cart> {
    use crate::models::{checkout::Cart as CartModel, sales::Order};
    let current = cart.get_cart().await?.ok_or_else(|| laravel::abort(404))?;
    let locked = CartModel::query()
        .filter(CartModel::id.eq(current.id))
        .lock_for_update()
        .first()
        .await?
        .filter(|model| {
            model.customer_id == current.customer_id
                && (model.is_active == Some(true) || model.is_buy_now == Some(true))
        })
        .ok_or_else(|| laravel::abort(404))?;
    if Order::query()
        .filter(Order::cart_id.eq(locked.id as i32))
        .exists()
        .await?
    {
        laravel::validation::invalid!(cart => trans("shop::app.checkout.cart.index.empty-product", &[]));
    }
    cart.set_cart(locked.clone()).await?;
    Ok(locked)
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

    laravel::db::transaction(async |_| {
        lock_checkout(&cart).await?;
        if !input["billing"].is_object() {
            laravel::validation::invalid!(billing => trans("shop::app.checkout.onepage.address.check-billing-address", &[]));
        }
        cart.save_addresses(input.clone()).await?;

        let Some(quote) = cart.collect_quote().await? else {
            return redirect_to_cart();
        };
        if quote.delivery != crate::checkout::quote::Delivery::NotRequired {
            let rates = quote.methods();

            return Ok(json_resource(json!({
                "redirect": false,
                "data": { "shippingMethods": shipping_methods(&rates).await? },
            })));
        }

        Ok(json_resource(json!({
            "redirect": false,
            "data": payment::methods::get_supported_payment_methods(&cart).await?,
        })))
    }).await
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
            let gross = &rate.price_incl_tax - &rate.discount_amount;
            let net = &gross - &rate.tax_amount;
            let display = core.config_str("sales.taxes.shopping_cart.display_shipping_amount");
            let price = if display == "excluding_tax" { &net } else { &gross };
            value["base_formatted_price"] = json!(core.format_price(price.to_f64(), None));
            if display == "both" {
                value["formatted_price_excl_tax"] = json!(core.format_price(net.to_f64(), None));
            }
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

    laravel::db::transaction(async |_| {
        let model = lock_checkout(&cart).await?;
        if model.shipping_address().first().await?.is_none() {
            laravel::validation::invalid!(shipping => trans("shop::app.checkout.onepage.address.check-shipping-address", &[]));
        }
        if cart.has_error().await?
            || !is_truthy(&input["shipping_method"])
            || !cart.save_shipping_method(&shipping_method).await?
        {
            return Ok(json(
                StatusCode::FORBIDDEN,
                json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? }),
            ));
        }

        Ok(json(
            StatusCode::OK,
            payment::methods::get_supported_payment_methods(&cart).await?,
        ))
    }).await
}

/// `shop.checkout.onepage.payment_methods.store`.
pub async fn store_payment_method() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("payment", "required")]).await?;

    let cart = cart().await;
    let method = input["payment"].get("method").and_then(Value::as_str);

    laravel::db::transaction(async |_| {
        let model = lock_checkout(&cart).await?;
        if !is_payment_method_available(&cart, method).await? {
            return Ok(json(
                StatusCode::FORBIDDEN,
                json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? }),
            ));
        }
        if model.billing_address().first().await?.is_none() {
            laravel::validation::invalid!(billing => trans("shop::app.checkout.onepage.address.check-billing-address", &[]));
        }
        let Some(quote) = cart.collect_quote().await? else {
            return redirect_to_cart();
        };
        if quote.delivery != crate::checkout::quote::Delivery::NotRequired && quote.selected().is_none() {
            laravel::validation::invalid!(shipping_method => trans("shop::app.checkout.cart.specify-shipping-method", &[]));
        }
        if cart.has_error().await?
            || cart.save_payment_method(&input["payment"]).await?.is_none()
        {
            return Ok(json(
                StatusCode::FORBIDDEN,
                json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? }),
            ));
        }

        let data = quote_resource(&quote, None).await?;
        Ok(json(StatusCode::OK, json!({ "cart": data })))
    }).await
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

    let Some(model) = cart.get_cart().await? else {
        return redirect_to_cart();
    };
    let Some(gateway) = (match model.payment().first().await? {
        Some(payment) => gateways::find(&payment.method),
        None => None,
    }) else {
        laravel::validation::invalid!(payment => trans("shop::app.checkout.cart.specify-payment-method", &[]));
    };

    place_order_for_gateway(&session, &cart, &model, gateway.as_ref(), input).await
}

/// The order of a cart paid with a registered gateway, placed once: the cart's row stays locked
/// while its order is looked up, placed and handed to the gateway, so a repeated or concurrent
/// submission ends on the same order and payment. An order the cart already became through
/// another method is left to that method.
///
/// A method paid outside the store sends the shopper to the standard confirmation
/// (`shop.checkout.onepage.success`), which shows the order this flashes to the session.
async fn place_order_for_gateway(
    session: &Session,
    cart: &Cart,
    model: &crate::models::checkout::Cart,
    gateway: &dyn gateways::Gateway,
    input: Value,
) -> laravel::Result<Response> {
    let checked_method = model.shipping_method.clone();
    let additional = model
        .shipping_address()
        .first()
        .await?
        .and_then(|a| a.additional)
        .unwrap_or_default();
    let pending = shipping::registry::selection(model.shipping_method.as_deref(), &additional);
    let mut verified = match &pending {
        Some((carrier, choice)) => match choice.id.as_deref() {
            Some(id) => carrier.verify_selection(id).await,
            None => Ok(None),
        },
        _ => Ok(None),
    };
    let mut admission = reservations::Admission::default();
    let placed = loop {
        let placed = laravel::db::transaction(async |_| {
        let Some(locked) = crate::models::checkout::Cart::query()
            .filter(crate::models::checkout::Cart::id.eq(model.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(None);
        };

        if locked.customer_id != model.customer_id || locked.is_buy_now != model.is_buy_now {
            return Ok(None);
        }
        let order = match crate::models::sales::Order::query()
            .filter(crate::models::sales::Order::cart_id.eq(model.id as i32))
            .first()
            .await?
        {
            // The first transaction already handed the order to its gateway.
            Some(_) => return Ok(None),
            None => {
                if locked.is_active != Some(true) && locked.is_buy_now != Some(true) {
                    return Ok(None);
                }
                cart.set_cart(locked).await?;
                if cart.requires_sign_in_to_checkout(auth::check(session).await?).await? {
                    return Ok(Some(Err(redirect_to_sign_in(session, &input)?)));
                }
                let Some(quote) = cart.collect_with_method(None, true).await? else {
                    return Ok(None);
                };
                let model = &quote.cart;
                let fresh = quote_resource(&quote, None).await?;
                let Some(reviewed) = input["quote_version"].as_str()
                    .filter(|v| v.len() == 64 && v.bytes().all(|c| c.is_ascii_hexdigit()))
                else {
                    laravel::validation::invalid!(quote_version => trans("shop::app.checkout.cart.review-required", &[]));
                };
                let selection_changed = checked_method != model.shipping_method
                    || pending.as_ref().and_then(|(_, choice)| choice.id.as_deref()) != fresh["delivery_selection"].as_str();
                if !fresh["charge_is_current"].as_bool().unwrap_or(false)
                    || Some(reviewed) != fresh["quote_version"].as_str()
                    || fresh["payment_method"] != gateway.code()
                    || selection_changed
                {
                    return Ok(Some(Err(json(
                        StatusCode::CONFLICT,
                        json!({
                            "cart": fresh, "reason": if fresh["charge_is_current"]==false {"shipping_unavailable"} else {"quote_changed"},
                            "message": trans("shop::app.checkout.cart.quote-changed", &[])
                        }),
                    ))));
                }
                let mut delivery = fresh["shipping_address"]["additional"].clone();
                if let Some((_, choice)) = &pending {
                    if verified.is_err() {
                        return std::mem::replace(&mut verified, Ok(None)).map(|_| None);
                    }
                    let Some(point) = verified.as_ref().ok().cloned().flatten() else {
                        laravel::validation::invalid!(choice.field => choice.message.clone());
                    };
                    delivery[choice.key] = point;
                }
                if cart.has_error().await? {
                    laravel::validation::invalid!(items => trans("shop::app.checkout.cart.inventory-warning", &[]));
                }
                if !gateway.is_available(cart).await? {
                    return Ok(Some(Err(json(StatusCode::CONFLICT, json!({
                        "cart":fresh,"reason":"payment_unavailable",
                        "message": trans("shop::app.checkout.cart.specify-payment-method", &[])
                    })))));
                }
                if let Err(error) = validate_order(session, cart).await {
                    if error.downcast_ref::<laravel::validation::InvalidInput>().is_some() {
                        return Err(error);
                    }
                    return Ok(Some(Err(json(
                        StatusCode::UNPROCESSABLE_ENTITY,
                        json!({"message":error.to_string()}),
                    ))));
                }
                let requested_locale = crate::support::core::current().requested_locale_code();
                let locale = input
                    .get("document_locale")
                    .or_else(|| input["orderData"].get("document_locale"))
                    .and_then(Value::as_str)
                    .unwrap_or(&requested_locale);
                let accepted = input
                    .get("accepted_document_versions")
                    .or_else(|| input["orderData"].get("accepted_document_versions"));
                crate::cms::documents::prepare_cart(model, locale, Some(accepted.unwrap_or(&Value::Null))).await?;

                let mut data = transformers::order_resource_with_payment_data(model, input["orderData"].clone()).await?;
                if delivery.is_object() && data["shipping_address"].is_object() {
                    data["shipping_address"]["additional"] = delivery;
                }
                if data["payment"]["method"] != gateway.code() {
                    return Ok(None);
                }
                order_creation::create(&data).await?
            }
        };

        let redirect_url = gateway.checkout_redirect(&order).await?;

        Ok(Some(Ok((order.id, redirect_url))))
    })
    .await;
        match admission.again(&placed).await {
            Ok(true) => continue,
            Ok(false) => break placed,
            Err(error) => break Err(error),
        }
    };

    let (order_id, redirect_url) = match placed {
        Ok(Some(Ok(placed))) => placed,
        Ok(Some(Err(response))) => return Ok(response),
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
        Err(error) => match error.downcast_ref::<reservations::Refused>() {
            Some(refused) => {
                return Ok(json(
                    StatusCode::CONFLICT,
                    json!({ "reason": refused.reason.code(), "message": refused.reason.message() }),
                ));
            }
            None => return Err(error),
        },
    };

    cart.deactivate_cart().await?;

    let success_url = routes::url("shop.checkout.onepage.success", vec![])?;
    let confirms_here = redirect_url == success_url;

    if confirms_here || payment::is_offline(gateway.code()) {
        session.flash("order_id", order_id);
    }

    Ok(json_resource(json!({
        "redirect": true,
        "redirect_url": if confirms_here {
            redirect_url
        } else {
            with_buy_now(&redirect_url, model)?
        },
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

/// `OnepageController::isPaymentMethodAvailable`: the method is registered by a package and
/// available for the cart.
async fn is_payment_method_available(cart: &Cart, method: Option<&str>) -> laravel::Result<bool> {
    let Some(method) = method.filter(|method| !method.is_empty()) else {
        return Ok(false);
    };

    payment::is_available(cart, method).await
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
