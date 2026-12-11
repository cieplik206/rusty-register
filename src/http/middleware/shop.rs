//! The storefront's middleware: the `shop` group of `Webkul\Shop\Providers\ShopServiceProvider`
//! (`Theme`, `Locale`, `Currency`, `ResolveBuyNowCart`) and `customer`
//! (`Webkul\Shop\Http\Middleware\AuthenticateCustomer`).

use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::json;

use crate::checkout::cart::parse_buy_now_token;
use crate::http::auth::customer as auth;
use crate::http::cart;
use crate::support::{core, routes, translator, views};

/// `Theme`, `Locale`, `Currency` and `ResolveBuyNowCart`. The theme follows the current channel
/// wherever it is read, so only the locale, the currency and the cart are applied here. The
/// customer the session keeps signs in for the request, and the request's cart is built on the
/// visitor's session.
#[middleware]
pub async fn shop(request: Request, next: Next) -> laravel::Result<Response> {
    let core = core::current();
    let session = request.session()?.clone();

    if let Some(channel) = core.current_channel() {
        let locales: Vec<String> = core
            .channel_locales(channel)
            .iter()
            .map(|locale| locale.code.clone())
            .collect();
        let mut locale = request_input("locale");
        if !locale.as_ref().is_some_and(|code| locales.contains(code)) {
            locale = session.get::<String>("locale");
        }
        if !locale.as_ref().is_some_and(|code| locales.contains(code)) {
            locale = core.channel_default_locale(channel).map(|locale| locale.code.clone());
        }
        if let Some(locale) = locale {
            translator::set_locale(locale.clone());
            session.put("locale", locale);
        }

        let currencies: Vec<String> = core
            .channel_currencies(channel)
            .iter()
            .map(|currency| currency.code.clone())
            .collect();
        let mut currency = request_input("currency");
        if !currency.as_ref().is_some_and(|code| currencies.contains(code)) {
            currency = session.get::<String>("currency");
        }
        if !currency.as_ref().is_some_and(|code| currencies.contains(code)) {
            currency = core
                .channel_base_currency(channel)
                .map(|currency| currency.code.clone());
        }
        if let Some(currency) = currency {
            core.set_current_currency(&currency);
            session.put("currency", currency);
        }
    }

    resolve_cart(&session).await?;

    crate::theme::sections::load_layout_sections().await?;

    let response = next.run(request).await;

    cart::sync(&session).await;

    Ok(response)
}

/// `cart.buy_now` (`Webkul\Checkout\Http\Middleware\ResolveBuyNowCart`), for the payment
/// gateways' routes outside the `shop` group: the request's cart, pointed at the buy now cart the
/// request names.
#[middleware]
pub async fn cart_buy_now(request: Request, next: Next) -> laravel::Result<Response> {
    // A route that runs without a session (a gateway's server-to-server callback) has no visitor.
    let Ok(session) = request.session().cloned() else {
        return Ok(next.run(request).await);
    };

    resolve_cart(&session).await?;

    let response = next.run(request).await;

    cart::sync(&session).await;

    Ok(response)
}

/// The customer the session keeps, signed in for the request, and the request's cart built on the
/// visitor's session, pointed at the buy now cart the `buy_now` input names.
async fn resolve_cart(session: &Session) -> laravel::Result<()> {
    let customer = auth::user(session).await?;
    sign_in_for_request(customer.clone()).await;

    let cart = cart::install(session, customer).await;

    let input = crate::http::handlers::shop::input();
    if let Some(cart_id) = parse_buy_now_token(input["buy_now"].as_str()) {
        cart.use_buy_now_cart(cart_id).await?;
    }

    views::cart::share_cart(&cart).await
}

/// The customer the request acts for: `auth()->guard('customer')->user()` for the domain code and
/// the templates.
pub async fn sign_in_for_request(customer: Option<crate::models::customer::Customer>) {
    views::shop::set_customer(customer.as_ref());
    crate::customer::set_current_customer(customer).await;
}

/// `AuthenticateCustomer`: lets an active customer of the current channel through.
#[middleware]
pub async fn authenticate_customer(request: Request, next: Next) -> laravel::Result<Response> {
    let session = request.session()?.clone();
    let expects_json = expects_json(&request);

    let Some(customer) = auth::user(&session).await? else {
        if expects_json {
            return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "message": "" }))).into_response());
        }

        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    };

    if customer.status == 0 {
        auth::logout(&session);
        sign_in_for_request(None).await;

        let message = translator::trans("shop::app.customers.login-form.not-activated", &[]);
        if expects_json {
            return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "message": message }))).into_response());
        }

        session.flash("warning", message);
        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    }

    let core = core::current();
    let current_channel = core.current_channel();

    if let Some(channel_id) = customer.channel_id
        && Some(channel_id) != current_channel.map(|channel| channel.id)
    {
        let hostname = core
            .channel_by_id(channel_id)
            .and_then(|channel| channel.hostname.clone())
            .filter(|hostname| !hostname.is_empty());

        if let Some(hostname) = hostname
            && Some(&hostname) != current_channel.and_then(|channel| channel.hostname.as_ref())
        {
            let uri = request_uri(&request);
            return Ok(Redirect::to(format!("{}{uri}", hostname.trim_end_matches('/'))).into_response());
        }

        auth::logout(&session);
        sign_in_for_request(None).await;

        if expects_json {
            return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "message": "" }))).into_response());
        }

        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    }

    Ok(next.run(request).await)
}

/// `$request->expectsJson()`: an AJAX request that accepts anything, or one that wants JSON.
pub fn expects_json(request: &Request) -> bool {
    let ajax = request
        .header("x-requested-with")
        .is_some_and(|value| value.eq_ignore_ascii_case("XMLHttpRequest"));
    let accepts_any = request
        .header("accept")
        .is_none_or(|accept| accept.split(',').any(|kind| matches!(kind.trim(), "*/*" | "*")));

    (ajax && accepts_any) || request.wants_json()
}

/// `request()->get($key)`: a non-empty text value of the query string or the body.
fn request_input(key: &str) -> Option<String> {
    crate::http::handlers::shop::input()[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// `$request->getRequestUri()`: the path and query string.
fn request_uri(request: &Request) -> String {
    let full = request.full_url();
    let origin = request.origin();
    full.strip_prefix(&origin).map(str::to_owned).unwrap_or(full)
}

/// `EnsureGDPRIsEnabled`: the GDPR pages are not found while the store has GDPR off.
#[middleware]
pub async fn ensure_gdpr_is_enabled(request: Request, next: Next) -> laravel::Result<Response> {
    let core = core::load().await?;

    if !core::config::is_truthy(&core.config_data("general.gdpr.settings.enabled")) {
        return Err(laravel::abort(404));
    }

    Ok(next.run(request).await)
}
