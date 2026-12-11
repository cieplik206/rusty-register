//! The storefront's routes: `packages/Webkul/Shop/src/Routes`. Every one runs the `shop`
//! middleware (`ShopServiceProvider`'s `Theme`, `Locale`, `Currency` and `ResolveBuyNowCart`);
//! the JSON API under `/api` is a web route like the pages, as Bagisto registers it in the `web`
//! group so it shares the shopper's session.

use laravel::http::middleware::{Throttle, ValidateSignature};
use laravel::prelude::*;

use crate::fpc::middleware::cache_response;
use crate::http::handlers::admin::data_grid;
use crate::http::handlers::shop::{
    api, booking_products, checkout, customers, eu_withdrawals, home, pages, products, search, sitemap, web_mcp,
};
use crate::http::middleware::admin::no_cache;
use crate::http::middleware::maintenance::prevent_requests_during_maintenance;
use crate::http::middleware::preview::preview;
use crate::http::middleware::shop::{authenticate_customer, ensure_gdpr_is_enabled, shop};

pub fn routes(route: &mut Router) {
    route
        .middleware(shop)
        .middleware(prevent_requests_during_maintenance)
        .group(|route| {
            webmcp_routes(route);
            api_routes(route);
            store_front_routes(route);
            customer_routes(route);
            checkout_routes(route);
        });
}

/// `Routes/webmcp-routes.php`.
fn webmcp_routes(route: &mut Router) {
    route.prefix("/webmcp").group(|route| {
        route.get("/product", web_mcp::product);
        route.get("/wishlist/add", web_mcp::add_to_wishlist);
    });
}

/// `Routes/store-front-routes.php`.
fn store_front_routes(route: &mut Router) {
    route.get("/page/{slug}", pages::cms_page).middleware(cache_response);

    route.get("/sitemap.xml", sitemap::index);
    route.get("/sitemap-blog.xml", sitemap::blog);
    route.get("/robots.txt", sitemap::robots);

    route.get("/", home::index).middleware(cache_response);
    route.get("/appearance-preview", home::preview).middleware(preview);
    route.get("/contact-us", home::contact_us).middleware(cache_response);
    route
        .post("/contact-us/send-mail", home::send_contact_us_mail)
        .middleware(cache_response);

    route.get("/search", search::index).middleware(cache_response);
    route
        .post("/search/upload", search::upload)
        .middleware(Throttle::per_minute(10));

    route.post("/subscription", pages::subscribe);
    route.get("/subscription/{token}", pages::unsubscribe);

    route.get("/compare", pages::compare).middleware(cache_response);

    route.get("/downloadable/download-sample/{type}/{id}", products::download_sample);
    route.get("/product/{id}/{attribute_id}", products::download);

    route.get("/booking-slots/{id}", booking_products::index);

    route.prefix("/withdraw").middleware(no_cache).group(|route| {
        let lookup = || Throttle::per_minute(5).bucket("eu-withdraw-lookup");
        let submit = || Throttle::per_minute(20).bucket("eu-withdraw-submit");

        route.get("/", eu_withdrawals::lookup_form).middleware(lookup());
        route
            .post("/lookup", eu_withdrawals::lookup_submit)
            .middleware(lookup());
        route
            .get("/{orderId}/create", eu_withdrawals::guest_create)
            .middleware(ValidateSignature)
            .middleware(submit());
        route
            .post("/{orderId}/store", eu_withdrawals::guest_store)
            .middleware(ValidateSignature)
            .middleware(submit());
        route
            .get("/confirmation/{uuid}", eu_withdrawals::guest_confirmation)
            .middleware(ValidateSignature);
    });
}

/// `Routes/checkout-routes.php`.
fn checkout_routes(route: &mut Router) {
    route.get("/checkout/cart", checkout::cart_index);
    route.get("/checkout/onepage", checkout::onepage_index);
    route.get("/checkout/onepage/success", checkout::onepage_success);
}

/// `Routes/api.php`.
fn api_routes(route: &mut Router) {
    route.prefix("/api").group(|route| {
        route.prefix("/core").group(|route| {
            route.get("/countries", api::core::countries);
            route.get("/states", api::core::states);
        });

        route.prefix("/categories").group(|route| {
            route.get("/", api::categories::index).middleware(preview);
            route.get("/tree", api::categories::tree);
            route.get("/attributes", api::categories::attributes);
            route.get("/attributes/{attribute_id}/options", api::categories::attribute_options);
            route.get("/max-price/{id?}", api::categories::max_price);
        });

        route.prefix("/products").group(|route| {
            route.get("/", api::products::index).middleware(preview);
            route
                .prefix("/{card}/stock-alerts/{variant}")
                .middleware(no_cache)
                .group(|route| {
                    use crate::shop::stock_alerts;
                    route.get("/", stock_alerts::show);
                    route
                        .post("/", stock_alerts::store)
                        .middleware(Throttle::per_minute(10).bucket("stock-alerts"));
                    route.delete("/", stock_alerts::destroy);
                });
            route.get("/{id}/related", api::products::related);
            route.get("/{id}/up-sell", api::products::up_sell);
        });

        route.prefix("/product/{id}").group(|route| {
            route.get("/reviews", api::reviews::index);
            route
                .post("/review", api::reviews::store)
                .middleware(Throttle::per_minute(10));
            route
                .get("/reviews/{review_id}/translate", api::reviews::translate)
                .middleware(Throttle::per_minute(10));
        });

        route.prefix("/compare-items").group(|route| {
            route.get("/", api::compare::index);
            route.post("/", api::compare::store);
            route.delete("/", api::compare::destroy);
            route.delete("/all", api::compare::destroy_all);
        });

        route.prefix("/checkout/cart").group(|route| {
            route.get("/", api::cart::index);
            route.post("/", api::cart::store);
            route.put("/", api::cart::update);
            route.delete("/", api::cart::destroy);
            route.delete("/selected", api::cart::destroy_selected);
            route.post("/move-to-wishlist", api::cart::move_to_wishlist);
            route
                .post("/coupon", api::cart::store_coupon)
                .middleware(Throttle::per_minute(10));
            route.post("/estimate-shipping-methods", api::cart::estimate_shipping_methods);
            route.delete("/coupon", api::cart::destroy_coupon);
            route.get("/cross-sell", api::cart::cross_sell_products);
        });

        route.prefix("/checkout/onepage").group(|route| {
            route.get("/summary", api::onepage::summary);
            route.post("/addresses", api::onepage::store_address);
            route.post("/shipping-methods", api::onepage::store_shipping_method);
            route.post("/payment-methods", api::onepage::store_payment_method);
            route.post("/orders", api::onepage::store_order);
        });

        route.post("/customer/login", api::customer::login);

        route
            .prefix("/customer")
            .middleware(authenticate_customer)
            .group(|route| {
                route.prefix("/addresses").group(|route| {
                    route.get("/", api::addresses::index);
                    route.post("/", api::addresses::store);
                    route.put("/edit/{id?}", api::addresses::update);
                });

                route.prefix("/wishlist").group(|route| {
                    route.get("/", api::wishlist::index);
                    route.post("/", api::wishlist::store);
                    route.post("/{id}/move-to-cart", api::wishlist::move_to_cart);
                    route.delete("/all", api::wishlist::destroy_all);
                    route.delete("/{id}", api::wishlist::destroy);
                });
            });
    });
}

/// `Routes/customer-routes.php`.
fn customer_routes(route: &mut Router) {
    route.prefix("/customer").group(|route| {
        route.get("/forgot-password", customers::passwords::create);
        route
            .post("/forgot-password", customers::passwords::store)
            .middleware(Throttle::per_minute(6));

        route.get("/reset-password/{token}", customers::passwords::reset_create);
        route.post("/reset-password", customers::passwords::reset_store);

        route.get("/login", customers::sessions::index);
        route.post("/login", customers::sessions::store);

        route.get("/register", customers::registrations::index);
        route.post("/register", customers::registrations::store);
        route.get("/verify-account/{token}", customers::registrations::verify_account);
        route
            .get(
                "/resend/verification/{email}",
                customers::registrations::resend_verification_email,
            )
            .middleware(Throttle::per_minute(6));

        route
            .middleware(authenticate_customer)
            .middleware(no_cache)
            .group(|route| {
                route.get("/datagrid/look-up", data_grid::look_up);

                route.delete("/logout", customers::sessions::destroy);

                route.prefix("/account").group(|route| {
                    route.get("/", customers::account::account);

                    route.get("/profile", customers::account::index);
                    route.get("/profile/edit", customers::account::edit);
                    route.post("/profile/edit", customers::account::update);
                    route.post("/profile/destroy", customers::account::destroy);
                    route.get("/reviews", customers::account::reviews);

                    route.prefix("/gdpr").middleware(ensure_gdpr_is_enabled).group(|route| {
                        route.get("/", customers::gdpr::index);
                        route.post("/", customers::gdpr::store);
                        route.get("/pdf-view", customers::gdpr::pdf_view);
                        route.get("/html-view", customers::gdpr::html_view);
                        route.post("/revoke/{id}", customers::gdpr::revoke);
                    });

                    route
                        .get("/your-cookie-consent-preferences", customers::gdpr::cookie_consent)
                        .middleware(ensure_gdpr_is_enabled);

                    route.prefix("/addresses").group(|route| {
                        route.get("/", customers::addresses::index);
                        route.get("/create", customers::addresses::create);
                        route.post("/create", customers::addresses::store);
                        route.get("/edit/{id}", customers::addresses::edit);
                        route.put("/edit/{id}", customers::addresses::update);
                        route.patch("/edit/{id}", customers::addresses::make_default);
                        route.delete("/delete/{id}", customers::addresses::destroy);
                    });

                    route.get("/wishlist", customers::wishlist::index);

                    route.prefix("/orders").group(|route| {
                        route.get("/", customers::orders::index);
                        route.get("/view/{id}", customers::orders::show);
                        route.get("/reorder/{id}", customers::orders::reorder);
                        route.post("/cancel/{id}", customers::orders::cancel);
                        route.get("/print/Invoice/{id}", customers::orders::print_invoice);
                    });

                    route.prefix("/downloadable-products").group(|route| {
                        route.get("/", customers::downloadable_products::index);
                        route.get("/download/{id}", customers::downloadable_products::download);
                    });

                    route.prefix("/rma").group(|route| {
                        route.get("/", customers::rma::index);
                        route.get("/view/{id}", customers::rma::show);
                        route.get("/create", customers::rma::create);
                        route.post("/store", customers::rma::store);
                        route.get("/get-order-items/{orderId}", customers::rma::order_items);
                        route.get(
                            "/get-resolution-reasons/{resolutionType}",
                            customers::rma::resolution_reasons,
                        );
                        route.post("/update-status/{id}", customers::rma::update_status);
                        route.post("/reopen/{id}", customers::rma::reopen);
                        route.post("/cancel/{id}", customers::rma::cancel);
                        route.get("/get-messages", customers::rma::messages);
                        route.get("/attachments/{id}", customers::rma::attachment);
                        route.get("/images/{id}", customers::rma::image);
                        route.post("/send-message", customers::rma::send_message);
                    });

                    route.get("/orders/{orderId}/withdraw", customers::eu_withdrawals::create);
                    route.post("/orders/{orderId}/withdraw", customers::eu_withdrawals::store);
                    route.get("/withdrawals/{uuid}", customers::eu_withdrawals::show);
                });
            });
    });
}
