use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Throttle, Timeout};
use laravel::prelude::*;

use crate::http::handlers::{admin, installer};
use crate::http::middleware::admin::{bouncer, no_cache};
use crate::http::middleware::installer::installer_locale;
use crate::http::middleware::maintenance::prevent_requests_during_maintenance;
use crate::support::core::core_context;

/// `admin_url` is `config('app.admin_url')`, the admin panel's prefix.
pub fn routes(route: &mut Router, admin_url: &str) {
    let admin_prefix = format!("/{}", admin_url.trim_matches('/'));

    route
        .prefix(&admin_prefix)
        .middleware(prevent_requests_during_maintenance)
        .middleware(crate::admin_ui::middleware())
        .group(|route| {
            // The panel runtime's translations and routes, which the sign-in page needs too.
            route.get("/panel/bootstrap/{file}", crate::admin_ui::bootstrap);

            // Without an admin url both panels claim `/`; Laravel keeps the storefront's route,
            // which its provider registers last.
            if admin_prefix != "/" {
                route.get("/", admin::index);
            }
            route.get("/login", admin::sessions::create);
            route.post("/login", admin::sessions::store);

            auth_routes(route);

            // An unmatched URL under the panel's prefix: the panel's own 404 page.
            if admin_prefix != "/" {
                route.any("/{*path}", admin_not_found);
            }
        });

    route
        .prefix(&admin_prefix)
        .middleware(prevent_requests_during_maintenance)
        .middleware(crate::admin_ui::middleware())
        .middleware(bouncer)
        .middleware(no_cache)
        .group(|route| {
            route.get("/dashboard", admin::dashboard::index);
            route.get("/dashboard/stats", admin::dashboard::stats);
            route.delete("/logout", admin::sessions::destroy);

            account_routes(route);
            rest_routes(route);
            notification_routes(route);
            reporting_routes(route);
            catalog_routes(route);
            sales_routes(route);
            customers_routes(route);
            settings_routes(route);
            appearance_routes(route);
            configuration_routes(route);
            rma_routes(route);
            marketing_routes(route);
            cms_routes(route);
        });

    // The installer runs before the store's tables exist, so it skips `core()`, which loads them.
    route
        .middleware(installer_locale)
        .without_middleware::<core_context>()
        .group(|route| {
            route.get("/install", installer::index);

            route
                .prefix("/install/api")
                .without_middleware::<PreventRequestForgery>()
                .group(|route| {
                    route.post("/run-migration", installer::run_migration);
                    route
                        .post("/run-seeder", installer::run_seeder)
                        .middleware(Timeout::after(5.minutes()));
                    route
                        .post("/seed-sample-products", installer::seed_sample_products)
                        .middleware(Timeout::after(20.minutes()));
                    route.post("/create-admin-user", installer::create_admin_user);
                });
        });

    super::shop::routes(route);
    super::gateways::routes(route);
    social_login_routes(route);

    // Laravel Sanctum's route, in the `web` group only.
    route.get("/sanctum/csrf-cookie", crate::http::handlers::csrf_cookie::show);

    route
        .fallback(crate::http::handlers::shop::catalog::index)
        .middleware(crate::http::middleware::shop::shop)
        .middleware(prevent_requests_during_maintenance)
        .middleware(crate::fpc::middleware::cache_response)
        .without_middleware::<PreventRequestForgery>();
}

/// `Webkul\SocialLogin\Http\routes.php`: the `web` and `shop` middleware.
fn social_login_routes(route: &mut Router) {
    use crate::http::handlers::social_login;

    route.middleware(crate::http::middleware::shop::shop).group(|route| {
        route.get("/customer/social-login/{provider}", social_login::index);
        route.get("/customer/social-login/{provider}/callback", social_login::callback);
    });
}

/// The two factor verification, forget password and reset password routes of
/// `Webkul\Admin\Routes\auth-routes.php`, under the admin prefix and outside the `admin` group.
fn auth_routes(route: &mut Router) {
    use admin::{forget_password, reset_password, two_factor};

    route.get("/two-factor/verify", two_factor::show_verify_form);
    route
        .post("/two-factor/verify", two_factor::verify_two_factor_code)
        .middleware(Throttle::per_minute(5));

    route.get("/forget-password", forget_password::create);
    route
        .post("/forget-password", forget_password::store)
        .middleware(Throttle::per_minute(5));

    route.get("/reset-password/{token}", reset_password::create);
    route.post("/reset-password", reset_password::store);
}

/// The account and two factor authentication routes of `Webkul\Admin\Routes\rest-routes.php`.
fn account_routes(route: &mut Router) {
    use admin::{account, two_factor};

    route.get("/account", account::edit);
    route.put("/account", account::update);

    route.get("/two-factor/setup", two_factor::setup);
    route
        .post("/two-factor/enable", two_factor::enable)
        .middleware(Throttle::per_minute(5));
    route.post("/two-factor/disable", two_factor::disable);
}

/// The datagrid, command palette, TinyMCE and Magic AI routes of
/// `Webkul\Admin\Routes\rest-routes.php`, and `Webkul\Admin\Routes\help-routes.php`.
fn rest_routes(route: &mut Router) {
    use admin::{command_palette, data_grid, help, magic_ai, saved_filters, tinymce};

    route.get("/command-palette", command_palette::index);

    route.get("/datagrid/look-up", data_grid::look_up);
    route.post("/datagrid/saved-filters", saved_filters::store);
    route.get("/datagrid/saved-filters", saved_filters::index);
    route.put("/datagrid/saved-filters/{id}", saved_filters::update);
    route.delete("/datagrid/saved-filters/{id}", saved_filters::destroy);

    route.post("/tinymce/upload", tinymce::upload);

    route.post("/magic-ai/content", magic_ai::content);
    route.post("/magic-ai/image", magic_ai::image);

    route.get("/help", help::index);
}

/// `Webkul\Admin\Routes\notification-routes.php`.
fn notification_routes(route: &mut Router) {
    use admin::notifications;

    route.get("/notifications", notifications::index);
    route.get("/get-notifications", notifications::get_notifications);
    route.get("/viewed-notifications/{orderId}", notifications::viewed_notifications);
    route.post("/read-all-notifications", notifications::read_all_notifications);
}

/// The reporting routes of `Webkul\Admin\Routes\reporting-routes.php`.
fn reporting_routes(route: &mut Router) {
    use admin::reporting::{customers, products, sales};

    route.prefix("/reporting").group(|route| {
        route.get("/sales", sales::index);
        route.get("/sales/stats", sales::stats);
        route.get("/sales/export", sales::export);
        route.get("/sales/view", sales::view);
        route.get("/sales/view/stats", sales::view_stats);

        route.get("/customers", customers::index);
        route.get("/customers/stats", customers::stats);
        route.get("/customers/export", customers::export);
        route.get("/customers/view", customers::view);
        route.get("/customers/view/stats", customers::view_stats);

        route.get("/products", products::index);
        route.get("/products/stats", products::stats);
        route.get("/products/export", products::export);
        route.get("/products/view", products::view);
        route.get("/products/view/stats", products::view_stats);
    });
}

/// `Webkul\Admin\Routes\catalog-routes.php`, under the admin prefix.
fn catalog_routes(route: &mut Router) {
    use admin::catalog::{attributes, categories, families, presentation, product_options, products};

    route.prefix("/catalog").group(|route| {
        route.get("/attributes", attributes::index);
        route.get("/attributes/{id}/options", attributes::options);
        route.get("/attributes/create", attributes::create);
        route.post("/attributes/create", attributes::store);
        route.get("/attributes/edit/{id}", attributes::edit);
        route.put("/attributes/edit/{id}", attributes::update);
        route.delete("/attributes/edit/{id}", attributes::destroy);
        route.post("/attributes/mass-delete", attributes::mass_destroy);

        route.get("/categories", categories::index);
        route.get("/categories/create", categories::create);
        route.post("/categories/create", categories::store);
        route.get("/categories/edit/{id}", categories::edit);
        route.put("/categories/edit/{id}", categories::update);
        route.delete("/categories/edit/{id}", categories::destroy);
        route.post("/categories/mass-delete", categories::mass_destroy);
        route.post("/categories/mass-update", categories::mass_update);
        route.get("/categories/search", categories::search);
        route.get("/categories/tree", categories::tree);

        route.get("/products", products::index);
        route.post("/products/create", products::store);
        route.post("/products/copy/{id}", products::copy);
        route.get("/products/edit/{id}", products::edit);
        route.put("/products/edit/{id}", products::update);
        route.get("/products/edit/{id}/presentation", presentation::edit);
        route.put("/products/edit/{id}/card-family", presentation::update_family);
        route.put("/products/edit/{id}/size-chart", presentation::update_chart);
        route.delete("/products/edit/{id}", products::destroy);
        route.put("/products/edit/{id}/inventories", products::update_inventories);
        route.post("/products/upload-file/{id}", products::upload_link);
        route.post("/products/upload-sample/{id}", products::upload_sample);
        route.post("/products/mass-update", products::mass_update);
        route.post("/products/mass-delete", products::mass_destroy);
        route.get("/sync", products::sync);
        route.get(
            "/products/{id}/simple-customizable-options",
            product_options::customizable_options,
        );
        route.get("/products/{id}/configurable-options", product_options::configurable);
        route.get("/products/{id}/bundle-options", product_options::bundle);
        route.get("/products/{id}/grouped-options", product_options::grouped);
        route.get("/products/{id}/downloadable-options", product_options::downloadable);
        route.get("/products/downloadable-links/{id}/{type}", product_options::link_file);
        route.get("/products/downloadable-samples/{id}", product_options::sample_file);
        route.get(
            "/products/{id}/virtual-customizable-options",
            product_options::customizable_options,
        );
        route.get("/products/search", products::search);
        route.get("/products/{id}/{attribute_id}", products::download);

        route.get("/families", families::index);
        route.get("/families/create", families::create);
        route.post("/families/create", families::store);
        route.get("/families/edit/{id}", families::edit);
        route.put("/families/edit/{id}", families::update);
        route.delete("/families/edit/{id}", families::destroy);
    });
}

/// `Webkul\Admin\Routes\sales-routes.php`, under the admin prefix.
fn sales_routes(route: &mut Router) {
    use admin::sales::{
        booking_product, bookings, cart, eu_withdrawals, invoices, orders, refunds, shipments, transactions,
    };

    route.prefix("/sales").group(|route| {
        route.get("/invoices", invoices::index);
        route.post("/invoices/create/{order_id}", invoices::store);
        route.get("/invoices/view/{id}", invoices::show);
        route.post("/invoices/send-duplicate-email/{id}", invoices::send_duplicate_email);
        route.get("/invoices/print/{id}", invoices::print_invoice);
        route.post("/invoices/mass-update/state", invoices::mass_update_state);

        route.get("/booking-product/config/{productId}", booking_product::config);
        route.get("/booking-product/slots/{productId}", booking_product::slots);

        route.get("/cart/{id}", cart::index);
        route.post("/cart/create", cart::store);
        route.post("/cart/{id}/items", cart::store_item);
        route.put("/cart/{id}/items", cart::update_item);
        route.delete("/cart/{id}/items", cart::destroy_item);
        route.post("/cart/{id}/addresses", cart::store_address);
        route.post("/cart/{id}/shipping-methods", cart::store_shipping_method);
        route.post("/cart/{id}/payment-methods", cart::store_payment_method);
        route.post("/cart/{id}/coupon", cart::store_coupon);
        route.delete("/cart/{id}/coupon", cart::destroy_coupon);

        route.get("/orders", orders::index);
        route.get("/orders/create/{cartId}", orders::create);
        route.post("/orders/create/{cartId}", orders::store);
        route.get("/orders/view/{id}", orders::show);
        route.post("/orders/cancel/{id}", orders::cancel);
        route.get("/orders/reorder/{id}", orders::reorder);
        route.post("/orders/comment/{order_id}", orders::comment);
        route.get("/orders/search", orders::search);

        route.get("/refunds", refunds::index);
        route.post("/refunds/create/{order_id}", refunds::store);
        route.post("/refunds/update-totals/{order_id}", refunds::update_totals);
        route.get("/refunds/view/{id}", refunds::show);

        route.get("/shipments", shipments::index);
        route.post("/shipments/create/{order_id}", shipments::store);
        route.get("/shipments/view/{id}", shipments::show);

        route.get("/bookings", bookings::index);
        route.get("/bookings/get", bookings::get);

        route.get("/eu-withdrawals", eu_withdrawals::index);
        route.get("/eu-withdrawals/{id}", eu_withdrawals::show);
        route.post("/eu-withdrawals/{id}/decline", eu_withdrawals::decline);
        route.post("/eu-withdrawals/{id}/mark-refunded", eu_withdrawals::mark_refunded);
        route.post(
            "/eu-withdrawals/{id}/resend-confirmation",
            eu_withdrawals::resend_confirmation,
        );

        route.get("/transactions", transactions::index);
        route.post("/transactions/create", transactions::store);
        route.get("/transactions/view/{id}", transactions::view_transaction);
    });
}

/// `Webkul\Admin\Routes\customers-routes.php`, under the admin prefix.
fn customers_routes(route: &mut Router) {
    use admin::customers::{addresses, cart, compare, customer, gdpr, groups, orders, reviews, wishlist};

    route.get("/customers", customer::index);

    route.prefix("/customers").group(|route| {
        route.get("/view/{id}", customer::show);
        route.post("/create", customer::store);
        route.get("/search", customer::search);
        route.get("/login-as-customer/{id}", customer::login_as_customer);
        route.post("/note/{id}", customer::store_notes);
        route.put("/edit/{id}", customer::update);
        route.post("/mass-delete", customer::mass_destroy);
        route.post("/mass-update", customer::mass_update);
        route.post("/{id}", customer::destroy);

        route.get("/{id}/wishlist-items", wishlist::items);
        route.delete("/{id}/wishlist-items", wishlist::destroy);

        route.get("/{id}/compare-items", compare::items);
        route.delete("/{id}/compare-items", compare::destroy);

        route.post("/{id}/cart/create", cart::store);
        route.get("/{id}/cart/items", cart::items);
        route.delete("/{id}/cart/items", cart::destroy);

        route.get("/{id}/recent-order-items", orders::recent_items);

        route.get("/{id}/addresses", addresses::index);
        route.post("/{id}/addresses/create", addresses::store);
        route.put("/addresses/edit/{id}", addresses::update);
        route.post("/addresses/default/{id}", addresses::make_default);
        route.post("/addresses/delete/{id}", addresses::destroy);

        route.get("/reviews", reviews::index);
        route.get("/reviews/edit/{id}", reviews::edit);
        route.put("/reviews/edit/{id}", reviews::update);
        route.delete("/reviews/{id}", reviews::destroy);
        route.post("/reviews/mass-delete", reviews::mass_destroy);
        route.post("/reviews/mass-update", reviews::mass_update);

        route.get("/groups", groups::index);
        route.post("/groups/create", groups::store);
        route.put("/groups/edit", groups::update);
        route.delete("/groups/delete/{id}", groups::destroy);

        route.get("/gdpr", gdpr::index);
        route.get("/gdpr/edit/{id}", gdpr::edit);
        route.put("/gdpr/edit/{id}", gdpr::update);
        route.delete("/gdpr/delete/{id}", gdpr::delete);
    });
}

/// The RMA routes of `Webkul\Admin\Routes\sales-routes.php`, under the admin prefix.
fn rma_routes(route: &mut Router) {
    use admin::rma::{custom_fields, reasons, requests, rules, statuses};

    route.prefix("/sales/rma").group(|route| {
        route.get("/requests", requests::index);
        route.get("/requests/view/{id}", requests::show);
        route.get("/requests/create", requests::create);
        route.post("/requests/store", requests::store);
        route.get("/requests/get-order-items/{orderId}", requests::get_order_items);
        route.get(
            "/requests/get-resolution-reasons/{resolutionType}",
            requests::get_resolution_reasons,
        );
        route.post("/requests/update-status/{id}", requests::update_status);
        route.post("/requests/reopen/{id}", requests::re_open);
        route.get("/requests/get-messages", requests::get_messages);
        route.get("/requests/attachments/{id}", requests::attachment);
        route.get("/requests/images/{id}", requests::image);
        route.post("/requests/send-message", requests::send_message);

        route.get("/reasons", reasons::index);
        route.post("/reasons/store", reasons::store);
        route.get("/reasons/edit/{id}", reasons::edit);
        route.put("/reasons/update/{id}", reasons::update);
        route.delete("/reasons/delete/{id}", reasons::destroy);
        route.post("/reasons/mass-update", reasons::mass_update);
        route.post("/reasons/mass-delete", reasons::mass_destroy);

        route.get("/rma-status", statuses::index);
        route.post("/rma-status/store", statuses::store);
        route.get("/rma-status/edit/{id}", statuses::edit);
        route.put("/rma-status/update/{id}", statuses::update);
        route.delete("/rma-status/delete/{id}", statuses::destroy);
        route.post("/rma-status/mass-update", statuses::mass_update);
        route.post("/rma-status/mass-delete", statuses::mass_destroy);

        route.get("/rules", rules::index);
        route.post("/rules/store", rules::store);
        route.get("/rules/edit/{id}", rules::edit);
        route.put("/rules/update/{id}", rules::update);
        route.delete("/rules/delete/{id}", rules::destroy);
        route.post("/rules/mass-update", rules::mass_update);
        route.post("/rules/mass-delete", rules::mass_destroy);

        route.get("/custom-fields", custom_fields::index);
        route.get("/custom-fields/create", custom_fields::create);
        route.post("/custom-fields/store", custom_fields::store);
        route.get("/custom-fields/edit/{id}", custom_fields::edit);
        route.post("/custom-fields/update/{id}", custom_fields::update);
        route.delete("/custom-fields/delete/{id}", custom_fields::destroy);
        route.post("/custom-fields/mass-update", custom_fields::mass_update);
        route.post("/custom-fields/mass-delete", custom_fields::mass_destroy);
    });
}

/// `Webkul\Admin\Routes\settings-routes.php`, under the admin prefix.
fn settings_routes(route: &mut Router) {
    use admin::settings::{
        channels, currencies, exchange_rates, imports, inventory_sources, locales, roles, taxes, users,
    };

    route.prefix("/settings").group(|route| {
        route.get("/channels", channels::index);
        route.get("/channels/create", channels::create);
        route.post("/channels/create", channels::store);
        route.get("/channels/edit/{id}", channels::edit);
        route.put("/channels/edit/{id}", channels::update);
        route.delete("/channels/edit/{id}", channels::destroy);

        route.get("/currencies", currencies::index);
        route.post("/currencies/create", currencies::store);
        route.get("/currencies/edit/{id}", currencies::edit);
        route.put("/currencies/edit", currencies::update);
        route.delete("/currencies/edit/{id}", currencies::destroy);
        route.post("/currencies/mass-delete", currencies::mass_destroy);

        route.get("/exchange-rates", exchange_rates::index);
        route.post("/exchange-rates/create", exchange_rates::store);
        route.get("/exchange-rates/edit/{id}", exchange_rates::edit);
        route.get("/exchange-rates/update-rates", exchange_rates::update_rates);
        route.put("/exchange-rates/edit", exchange_rates::update);
        route.delete("/exchange-rates/edit/{id}", exchange_rates::destroy);

        route.get("/taxes/categories", taxes::categories_index);
        route.post("/taxes/categories", taxes::categories_store);
        route.get("/taxes/categories/edit/{id}", taxes::categories_edit);
        route.put("/taxes/categories/edit", taxes::categories_update);
        route.delete("/taxes/categories/edit/{id}", taxes::categories_destroy);

        route.get("/taxes/rates", taxes::rates_index);
        route.get("/taxes/rates/create", taxes::rates_create);
        route.post("/taxes/rates/create", taxes::rates_store);
        route.get("/taxes/rates/edit/{id}", taxes::rates_edit);
        route.put("/taxes/rates/edit/{id}", taxes::rates_update);
        route.delete("/taxes/rates/edit/{id}", taxes::rates_destroy);

        route.get("/data-transfer/imports", imports::index);
        route.get("/data-transfer/imports/create", imports::create);
        route.post("/data-transfer/imports/create", imports::store);
        route.get("/data-transfer/imports/edit/{id}", imports::edit);
        route.put("/data-transfer/imports/update/{id}", imports::update);
        route.delete("/data-transfer/imports/destroy/{id}", imports::destroy);
        route.get("/data-transfer/imports/import/{id}", imports::show_import);
        route.get("/data-transfer/imports/validate/{id}", imports::validate_import);
        route.get("/data-transfer/imports/validate-chunk/{id}", imports::validate_chunk);
        route.get("/data-transfer/imports/validate-queued/{id}", imports::validate_queued);
        route.get("/data-transfer/imports/validate-status/{id}", imports::validate_status);
        route.get("/data-transfer/imports/download-images/{id}", imports::download_images);
        route.get(
            "/data-transfer/imports/download-images-queued/{id}",
            imports::download_images_queued,
        );
        route.get(
            "/data-transfer/imports/download-images-status/{id}",
            imports::download_images_status,
        );
        // Synchronous catalogue imports also prepare the uploaded images before returning.
        route
            .get("/data-transfer/imports/start/{id}", imports::start)
            .middleware(Timeout::after(5.minutes()));
        route.get("/data-transfer/imports/link/{id}", imports::link);
        route.get("/data-transfer/imports/index/{id}", imports::index_data);
        route.get("/data-transfer/imports/stats/{id}", imports::stats);
        route.get("/data-transfer/imports/stats/{id}/{state}", imports::stats_in_state);
        route.get(
            "/data-transfer/imports/download-sample/{type}/{format}",
            imports::download_sample,
        );
        route.get(
            "/data-transfer/imports/download-sample-images-zip",
            imports::download_products_sample_zip,
        );
        route.get(
            "/data-transfer/imports/download-sample-images-zip/{type}",
            imports::download_sample_zip,
        );
        route.get("/data-transfer/imports/download/{id}", imports::download);
        route.get(
            "/data-transfer/imports/download-error-report/{id}",
            imports::download_error_report,
        );

        route.get("/inventory-sources", inventory_sources::index);
        route.get("/inventory-sources/create", inventory_sources::create);
        route.post("/inventory-sources/create", inventory_sources::store);
        route.get("/inventory-sources/edit/{id}", inventory_sources::edit);
        route.put("/inventory-sources/edit/{id}", inventory_sources::update);
        route.delete("/inventory-sources/edit/{id}", inventory_sources::destroy);

        route.get("/locales", locales::index);
        route.post("/locales/create", locales::store);
        route.get("/locales/edit/{id}", locales::edit);
        route.put("/locales/edit", locales::update);
        route.delete("/locales/edit/{id}", locales::destroy);

        route.get("/roles", roles::index);
        route.get("/roles/create", roles::create);
        route.post("/roles/create", roles::store);
        route.get("/roles/edit/{id}", roles::edit);
        route.put("/roles/edit/{id}", roles::update);
        route.delete("/roles/edit/{id}", roles::destroy);

        route.get("/users", users::index);
        route.post("/users/create", users::store);
        route.get("/users/edit/{id}", users::edit);
        route.put("/users/edit", users::update);
        route.delete("/users/edit/{id}", users::destroy);
        route.put("/users/confirm", users::destroy_self);
    });
}

/// `Webkul\Admin\Routes\web\configuration-routes.php`, under the admin prefix. The download's
/// slugs are required: optional parameters must end a route.
fn configuration_routes(route: &mut Router) {
    use admin::configuration::{self, cache_management, search_engines, storage_sync};

    route.get("/configuration/search", configuration::search);
    route.post("/configuration/cache-management/execute", cache_management::execute);
    route.post(
        "/configuration/search-engines/{engine}/test-connection",
        search_engines::test_connection,
    );
    route.get("/configuration/file-management/sync", storage_sync::status);
    route.post("/configuration/file-management/sync", storage_sync::sync);

    route.get("/configuration/{slug?}/{slug2?}", configuration::index);
    route.post("/configuration/{slug?}/{slug2?}", configuration::store);
    route.get("/configuration/{slug}/{slug2}/{path}", configuration::download);
}

/// `Webkul\Admin\Routes\appearance-routes.php`, under the admin prefix.
fn appearance_routes(route: &mut Router) {
    use admin::appearance::{sections, themes};

    route.prefix("/appearance").group(|route| {
        route.get("/themes", themes::index);
        route.get("/themes/{code}/impact", themes::impact);
        route.post("/themes/{code}/activate", themes::activate);

        route.get("/themes/{code}/sections", sections::index);
        route.post("/themes/{code}/sections", sections::store);
        route.post("/themes/{code}/sections/publish", sections::publish);
        route.post("/themes/{code}/sections/discard", sections::discard);

        route.post("/sections/edit/{id}", sections::update);
        route.delete("/sections/edit/{id}", sections::destroy);
        route.post("/sections/reorder", sections::reorder);
        route.get("/sections/{id}/fields", sections::fields);
        route.post("/sections/{id}/draft", sections::save_draft);
        route.post("/sections/{id}/duplicate", sections::duplicate);
        route
            .post("/sections/{id}/media", sections::upload_media)
            .middleware(LimitUploads::megabytes(51));
        route.post("/sections/{id}/status", sections::status);
    });
}

/// `Webkul\Admin\Routes\web\marketing-routes.php`, under the admin prefix.
/// `Webkul\Admin\Routes\cms-routes.php`, under the admin prefix.
fn cms_routes(route: &mut Router) {
    use admin::cms;

    route.get("/cms", cms::index);
    route.get("/cms/create", cms::create);
    route.post("/cms/create", cms::store);
    route.get("/cms/edit/{id}", cms::edit);
    route.put("/cms/edit/{id}", cms::update);
    route.get("/cms/edit/{id}/versions", cms::versions);
    route.post("/cms/edit/{id}/versions", cms::draft);
    route.put("/cms/edit/{id}/versions/{version}", cms::publish);
    route.delete("/cms/edit/{id}", cms::destroy);
    route.post("/cms/mass-delete", cms::mass_destroy);
}

fn marketing_routes(route: &mut Router) {
    use admin::marketing::communications::{campaigns, events, subscribers, templates};
    use admin::marketing::search_seo::{search_synonyms, search_terms, sitemaps, url_rewrites};

    route.prefix("/marketing").group(|route| {
        route.prefix("/promotions").group(|route| {
            use admin::marketing::promotions::{cart_rule_coupons, cart_rules, catalog_rules};

            route.get("/cart-rules", cart_rules::index);
            route.get("/cart-rules/create", cart_rules::create);
            route.post("/cart-rules/create", cart_rules::store);
            route.get("/cart-rules/copy/{id}", cart_rules::copy);
            route.get("/cart-rules/edit/{id}", cart_rules::edit);
            route.put("/cart-rules/edit/{id}", cart_rules::update);
            route.delete("/cart-rules/edit/{id}", cart_rules::destroy);

            route.post("/cart-rules/coupons/mass-delete", cart_rule_coupons::mass_destroy);
            route.get("/cart-rules/coupons/{id}", cart_rule_coupons::index);
            route.post("/cart-rules/coupons/{id}", cart_rule_coupons::store);
            route.delete("/cart-rules/coupons/edit/{id}", cart_rule_coupons::destroy);

            route.get("/catalog-rules", catalog_rules::index);
            route.get("/catalog-rules/create", catalog_rules::create);
            route.post("/catalog-rules/create", catalog_rules::store);
            route.get("/catalog-rules/edit/{id}", catalog_rules::edit);
            route.put("/catalog-rules/edit/{id}", catalog_rules::update);
            route.delete("/catalog-rules/edit/{id}", catalog_rules::destroy);
        });

        route.prefix("/communications").group(|route| {
            route.get("/email-templates", templates::index);
            route.get("/email-templates/create", templates::create);
            route.post("/email-templates/create", templates::store);
            route.get("/email-templates/edit/{id}", templates::edit);
            route.put("/email-templates/edit/{id}", templates::update);
            route.delete("/email-templates/edit/{id}", templates::destroy);

            route.get("/events", events::index);
            route.post("/events/create", events::store);
            route.get("/events/edit/{id}", events::edit);
            route.put("/events/edit", events::update);
            route.delete("/events/edit/{id}", events::destroy);

            route.get("/campaigns", campaigns::index);
            route.get("/campaigns/create", campaigns::create);
            route.post("/campaigns/create", campaigns::store);
            route.get("/campaigns/edit/{id}", campaigns::edit);
            route.put("/campaigns/edit/{id}", campaigns::update);
            route.delete("/campaigns/edit/{id}", campaigns::destroy);

            route.get("/subscribers", subscribers::index);
            route.get("/subscribers/edit/{id}", subscribers::edit);
            route.put("/subscribers/edit", subscribers::update);
            route.delete("/subscribers/edit/{id}", subscribers::destroy);
        });

        route.prefix("/search-seo").group(|route| {
            route.get("/url-rewrites", url_rewrites::index);
            route.post("/url-rewrites/create", url_rewrites::store);
            route.put("/url-rewrites/edit", url_rewrites::update);
            route.delete("/url-rewrites/edit/{id}", url_rewrites::destroy);
            route.post("/url-rewrites/mass-delete", url_rewrites::mass_destroy);

            route.get("/search-terms", search_terms::index);
            route.post("/search-terms/create", search_terms::store);
            route.put("/search-terms/edit", search_terms::update);
            route.delete("/search-terms/edit/{id}", search_terms::destroy);
            route.post("/search-terms/mass-delete", search_terms::mass_destroy);

            route.get("/search-synonyms", search_synonyms::index);
            route.post("/search-synonyms/create", search_synonyms::store);
            route.put("/search-synonyms/edit", search_synonyms::update);
            route.delete("/search-synonyms/edit/{id}", search_synonyms::destroy);
            route.post("/search-synonyms/mass-delete", search_synonyms::mass_destroy);

            route.get("/sitemaps", sitemaps::index);
            route.post("/sitemaps/create", sitemaps::store);
            route.get("/sitemaps/edit/{id}", sitemaps::edit);
            route.put("/sitemaps/edit", sitemaps::update);
            route.delete("/sitemaps/edit/{id}", sitemaps::destroy);
        });
    });
}

/// An unmatched URL under the admin prefix: 404, rendered as the panel's error page.
async fn admin_not_found() -> laravel::Result<Response> {
    Err(laravel::abort(404))
}
