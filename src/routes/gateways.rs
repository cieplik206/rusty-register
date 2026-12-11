//! The payment gateways' routes (`Http/routes.php` / `Routes/web.php` of `Webkul\Stripe`,
//! `Webkul\Paypal`, `Webkul\PayU`, `Webkul\Razorpay`, `Webkul\PhonePe` and `Webkul\PayGlocal`):
//! web routes with `cart.buy_now`, outside the storefront's `shop` group. A provider's
//! server-to-server calls skip the CSRF check.

use laravel::cookie::EncryptCookies;
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;
use laravel::session::StartSession;

use crate::http::handlers::gateways::{cashier, pay_glocal, pay_u, paypal, phone_pe, razorpay, stripe};
use crate::http::middleware::shop::cart_buy_now;
use crate::support::core::core_context;

pub fn routes(route: &mut Router) {
    // Laravel Cashier's payment page, which its service provider registers outside the `web`
    // group, under `cashier.path`.
    route
        .get("/stripe/payment/{id}", cashier::show)
        .without_middleware::<EncryptCookies>()
        .without_middleware::<StartSession>()
        .without_middleware::<PreventRequestForgery>()
        .without_middleware::<core_context>();

    route.middleware(cart_buy_now).group(|route| {
        route.prefix("/stripe").group(|route| {
            route.get("/redirect", stripe::redirect);
            route.get("/success", stripe::success);
            route.get("/cancel", stripe::cancel);
            route
                .post("/webhook", stripe::webhook)
                .without_middleware::<PreventRequestForgery>();
        });

        route.prefix("/payu").group(|route| {
            route.get("/redirect", pay_u::redirect);

            route
                .post("/success", pay_u::success)
                .without_middleware::<PreventRequestForgery>();
            route
                .post("/failure", pay_u::failure)
                .without_middleware::<PreventRequestForgery>();
            route
                .post("/cancel", pay_u::cancel)
                .without_middleware::<PreventRequestForgery>();
            route
                .post("/webhook", pay_u::webhook)
                .without_middleware::<PreventRequestForgery>();
        });

        route.prefix("/paypal/standard").group(|route| {
            route.get("/redirect", paypal::redirect);
            route.get("/success", paypal::success);
            route.get("/cancel", paypal::cancel);
            route
                .post("/ipn", paypal::ipn)
                .without_middleware::<PreventRequestForgery>();
        });

        route.prefix("/paypal/smart-button").group(|route| {
            route.get("/create-order", paypal::create_order);
            route.post("/capture-order", paypal::capture_order);
        });

        route.prefix("/razorpay/payment").group(|route| {
            route.get("/redirect", razorpay::redirect);
            route.get("/success", razorpay::payment_success);
            route.get("/fail", razorpay::payment_fail);
        });

        route.prefix("/phonepe").group(|route| {
            route.get("/redirect", phone_pe::redirect);
            route
                .get("/callback", phone_pe::callback)
                .without_middleware::<PreventRequestForgery>();
            route
                .post("/callback", phone_pe::callback)
                .without_middleware::<PreventRequestForgery>();
            route.get("/cancel", phone_pe::cancel);
            route
                .post("/webhook", phone_pe::webhook)
                .without_middleware::<PreventRequestForgery>();
        });

        route.prefix("/payglocal").group(|route| {
            route.get("/redirect", pay_glocal::redirect);
            route
                .post("/callback", pay_glocal::callback)
                .without_middleware::<StartSession>()
                .without_middleware::<PreventRequestForgery>();
            route.get("/success", pay_glocal::success);
            route
                .post("/webhook", pay_glocal::webhook)
                .without_middleware::<PreventRequestForgery>();
        });
    });
}
