//! The admin panel's user interface: Inertia pages rendered by a Vue 3 + TypeScript bundle.
//!
//! - [`AdminInertia`] is the Inertia middleware of the panel's routes: the root view, the asset
//!   version and the props every page shares (the signed-in admin, permissions, menu, store
//!   context, flash messages and old input).
//! - [`page`] renders a screen: the view name the handler rendered with MiniJinja before the
//!   port (`admin.sales.orders.view`) names the page component (`Admin/Sales/Orders/View`).
//! - [`bootstrap`] answers the translations and named routes the panel's runtime needs, per
//!   locale and cached by the browser.
//! - [`sections`] is the extension API: sections that packages add to screens.

pub mod assets;
pub mod frontend;
pub mod pages;
pub mod sections;

use laravel::inertia::{self, Props, RootPage};
use laravel::prelude::*;
use laravel::view::Html;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::models::user::PermissionType;
use crate::support::core::{self, Core};
use crate::support::{routes, translator};

/// The configuration values the panel's screens read (`core().getConfigData(..)` in the views
/// they were ported from), shared with every signed-in admin's page.
const SHARED_CONFIG: &[&str] = &[
    "catalog.inventory.stock_options.out_of_stock_threshold",
    "customer.address.information.street_lines",
    "general.design.admin_logo.logo_image",
    "general.design.admin_logo.favicon",
    "general.content.custom_scripts.custom_css",
    "sales.order_settings.reorder.admin",
    "sales.rma.setting.allowed_file_extension",
    "sales.rma.setting.default_allow_days",
    "sales.rma.setting.select_allowed_product_type",
    "sales.taxes.sales.display_prices",
    "sales.taxes.sales.display_shipping_amount",
    "sales.taxes.sales.display_subtotal",
    "sales.taxes.shopping_cart.display_prices",
    "sales.taxes.shopping_cart.display_shipping_amount",
    "sales.taxes.shopping_cart.display_subtotal",
    "customer.address.requirements.country",
    "customer.address.requirements.state",
    "customer.address.requirements.postcode",
    "general.magic_ai.settings.enabled",
    "general.magic_ai.content_generation.enabled",
    "general.magic_ai.image_generation.enabled",
    "magic_ai.admin_features.text_generation.providers",
    "magic_ai.admin_features.image_generation.providers",
];

/// The configuration a guest's screens read: the panel's logo and favicon.
const GUEST_CONFIG: &[&str] = &[
    "general.design.admin_logo.logo_image",
    "general.design.admin_logo.favicon",
];

/// The Inertia middleware of the admin panel's routes.
#[derive(Debug, Clone, Copy, Default)]
pub struct AdminInertia;

impl inertia::Middleware for AdminInertia {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        root_view(page)
    }

    fn version(&self) -> Option<String> {
        Some(assets::version())
    }

    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let session = request.session()?.clone();
        let csrf = session.token();
        let dark = request.cookie("dark_mode").is_some_and(|value| value == "1");
        let collapsed = request.cookie("sidebar_collapsed").is_some_and(|value| value == "1");
        let old: Value = session.get("_old_input").unwrap_or(Value::Null);
        let flash = json!({
            "success": session.get::<Value>("success"),
            "error": session.get::<Value>("error"),
            "warning": session.get::<Value>("warning"),
            "info": session.get::<Value>("info"),
        });

        Ok(inertia::props! {
            panel => inertia::lazy(move || async move {
                panel_props(csrf, dark, collapsed, old)
            }),
            flash => flash,
        })
    }
}

/// The admin panel's Inertia middleware, for a route group.
#[must_use]
pub const fn middleware() -> inertia::Adapter<AdminInertia> {
    inertia::middleware(AdminInertia)
}

/// The page component of a view name: `admin.sales.orders.view` → `Admin/Sales/Orders/View`.
#[must_use]
pub fn component(view: &str) -> String {
    let mut parts = vec!["Admin".to_owned()];
    for segment in view.split('.').skip(1) {
        parts.push(
            segment
                .split(['-', '_'])
                .map(|word| {
                    let mut chars = word.chars();
                    chars
                        .next()
                        .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                        .unwrap_or_default()
                })
                .collect(),
        );
    }
    parts.join("/")
}

/// Renders the screen ported from the MiniJinja view `view`, with `data` as its props.
pub fn page(view: &str, data: impl Serialize) -> inertia::Page {
    let props = match serde_json::to_value(data) {
        Ok(Value::Object(map)) => Value::Object(map),
        Ok(Value::Null) | Err(_) => Value::Object(Map::new()),
        Ok(other) => json!({ "data": other }),
    };
    inertia::render(component(view), props)
}

/// The signed-in admin's permissions: `None` for a role with every permission.
#[must_use]
pub fn permissions(core: &Core) -> Option<Vec<String>> {
    let admin = core.admin()?;
    let role = admin.role.try_loaded()?;
    (role.permission_type != PermissionType::All).then(|| role.permission_keys())
}

/// The admin a mount point's sections are resolved for.
#[must_use]
pub fn section_admin(core: &Core) -> Option<sections::AdminSummary> {
    let admin = core.admin()?;
    let role = admin.role.try_loaded()?;
    Some(sections::AdminSummary {
        id: admin.id,
        name: admin.name.clone(),
        permissions: (role.permission_type != PermissionType::All).then(|| role.permission_keys()),
    })
}

fn panel_props(csrf: String, dark: bool, collapsed: bool, old: Value) -> Value {
    let Some(core) = core::try_current() else {
        return json!({ "csrf_token": csrf, "old": old });
    };
    let request = core.request();
    let locale = translator::locale();

    let admin = core.admin().map(|admin| {
        let role = admin.role.try_loaded();
        json!({
            "id": admin.id,
            "name": admin.name,
            "email": admin.email,
            "image": admin.image,
            "image_url": admin.image.as_deref().filter(|image| !image.is_empty()).map(crate::support::storage::url),
            "role": role.map(|role| json!({ "id": role.id, "name": role.name, "permission_type": role.permission_type })),
            "two_factor_enabled": admin.two_factor_enabled,
        })
    });
    let permissions = match core.admin() {
        Some(_) => permissions(&core).map_or(json!("all"), |keys| json!(keys)),
        None => json!([]),
    };

    let menu = if core.admin().is_some() { menu(&core) } else { json!([]) };

    // A guest (the sign-in, password and error screens) gets what those screens draw: the panel's
    // logo, the storage URL and the admin contact. The store's channels, currencies, settings,
    // AI models and the screens' configuration are for signed-in admins only.
    let guest = core.admin().is_none();
    let shared_config: &[&str] = if guest { GUEST_CONFIG } else { SHARED_CONFIG };
    let mut configs = Map::new();
    for key in shared_config {
        configs.insert((*key).to_owned(), core.config_data(key));
    }

    let channel = |channel: &crate::models::core::Channel| {
        serde_json::to_value(crate::support::views::channel::channel_value(&core, channel)).unwrap_or_default()
    };
    let direction = core.current_locale().map_or("ltr", |locale| locale.direction_str());

    let admin_email = core.admin_email_details();
    let admin_email = json!({ "name": admin_email.name, "email": admin_email.email });
    let route = json!({
        "name": request.route_name,
        "params": request.route_params.iter().map(|(key, value)| (key.clone(), Value::String(value.clone()))).collect::<Map<String, Value>>(),
        "url": request.url,
        "full_url": request.full_url,
        "previous_url": request.previous_url,
        "query": request.query,
    });
    let ui = json!({
        "locale": locale,
        "direction": direction,
        "dark": dark,
        "sidebar_collapsed": collapsed,
        "theme": theme(),
        "bootstrap_url": bootstrap_url(&locale),
        // Bagisto's logo beside the version in the account menu, through the image cache.
        "bagisto_logo_url": bagisto_logo_url(),
        "shop_assets": shop_assets(),
    });

    if guest {
        return json!({
            "csrf_token": csrf,
            "old": old,
            "admin": null,
            "permissions": [],
            "menu": [],
            "route": route,
            "ui": ui,
            "app": {
                "name": laravel::config().app.name,
                "url": laravel::config().app.url,
                "admin_url": crate::support::core::config::admin_url(),
                "base_url": request.base_url,
                "debug": laravel::config().app.debug,
                "config": {},
            },
            "core": {
                "version": crate::support::core::VERSION,
                "locales": [],
                "current_locale": core.current_locale().map(crate::models::core::Locale::to_array),
                "currencies": [],
                "channels": [],
                "admin_email": admin_email,
                "configs": configs,
                "view_data": {},
                "ai_models": { "text": [], "image": [] },
                "storage_url": crate::support::storage::url(""),
            },
        });
    }

    let mut view_data = Map::new();
    for key in ["countries", "groupedStatesByCountries", "getGuestCustomerGroup"] {
        if let Some(value) = core.view_data(key) {
            view_data.insert(key.to_owned(), value);
        }
    }

    let providers = |key: &str| -> Vec<String> {
        core.config_str(key)
            .split(',')
            .map(str::trim)
            .filter(|provider| !provider.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let ai_models = json!({
        "text": crate::magic_ai::provider::models_for_providers(&providers("magic_ai.admin_features.text_generation.providers"), false),
        "image": crate::magic_ai::provider::models_for_providers(&providers("magic_ai.admin_features.image_generation.providers"), true),
    });

    json!({
        "csrf_token": csrf,
        "old": old,
        "admin": admin,
        "permissions": permissions,
        "menu": menu,
        "route": route,
        "ui": ui,
        "app": {
            "name": laravel::config().app.name,
            "url": laravel::config().app.url,
            "admin_url": crate::support::core::config::admin_url(),
            "base_url": request.base_url,
            "debug": laravel::config().app.debug,
            "config": screen_config(),
        },
        "core": {
            "version": crate::support::core::VERSION,
            "channels": core.all_channels().iter().map(channel).collect::<Vec<_>>(),
            "requested_channel": core.requested_channel().map(channel),
            "current_channel": core.current_channel().map(channel),
            "locales": core.all_locales().into_iter().map(crate::models::core::Locale::to_array).collect::<Vec<_>>(),
            "current_locale": core.current_locale().map(crate::models::core::Locale::to_array),
            "requested_locale": core.requested_locale(),
            "default_locale_code": core.default_channel().and_then(|channel| core.channel_default_locale(channel)).map(|locale| locale.code.clone()),
            "currencies": core.all_currencies(),
            "base_currency": core.base_currency(),
            "max_upload_size": core.max_upload_size(),
            "admin_email": admin_email,
            "configs": configs,
            "view_data": view_data,
            "ai_models": ai_models,
            "storage_url": crate::support::storage::url(""),
            "date_ranges": date_ranges(),
        },
    })
}

/// The keys of Bagisto's declarative configuration that screens read with `$config(key)`.
const SCREEN_CONFIG_KEYS: [&str; 8] = [
    "product_types",
    "importers",
    "themes.shop",
    "themes.admin-default",
    "mail.default",
    "app.default_country",
    "app.currency",
    "app.channel",
];

/// `config($key)` for [`SCREEN_CONFIG_KEYS`], as the replaced views read it.
fn screen_config() -> Value {
    use crate::support::core::config;

    SCREEN_CONFIG_KEYS
        .iter()
        .map(|key| {
            let value = match *key {
                "app.currency" => Value::from(config::app_currency()),
                "app.channel" => Value::from(config::app_channel()),
                _ => config::get(key).cloned().unwrap_or(Value::Null),
            };
            ((*key).to_owned(), value)
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// The admin menu the signed-in admin may see, with the item of the current page marked.
fn menu(core: &Core) -> Value {
    let menu = core.menu();
    let mut menu = menu.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let items = menu.items(crate::support::menu::ADMIN).unwrap_or_default();
    let current = menu.current_key().to_owned();

    let mut entries: Vec<_> = items.iter().map(|entry| menu_item(entry, &current)).collect();
    entries.extend(pages::menu(core));
    Value::Array(entries)
}

fn menu_item(item: &crate::support::menu::MenuItem, current: &str) -> Value {
    json!({
        "key": item.key,
        "name": item.name,
        "url": leaf_url(item),
        "icon": item.icon,
        "active": item.is_active(current),
        "children": item.children.iter().map(|child| menu_item(child, current)).collect::<Vec<_>>(),
    })
}

/// Where an item links: a parent to its first child, down to the first page with no children,
/// where Bagisto's layout ends up once it has read the menu for the sidebar and the drawer.
fn leaf_url(item: &crate::support::menu::MenuItem) -> String {
    item.children.first().map_or_else(|| item.url(), leaf_url)
}

/// The shop's palette: `data-theme` on the root element, from `ADMIN_THEME`.
fn theme() -> Option<String> {
    std::env::var("ADMIN_THEME")
        .ok()
        .map(|theme| theme.trim().to_owned())
        .filter(|theme| !theme.is_empty() && theme.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
}

/// `image_url('bagisto.png', 'logo')`: the logo through the image cache route, when it serves it.
/// The shop theme's images that screens show (`bagisto_asset($path, 'shop')`), by path.
const SHOP_ASSETS: [&str; 1] = ["images/medium-product-placeholder.webp"];

fn shop_assets() -> Value {
    SHOP_ASSETS
        .iter()
        .filter_map(|path| {
            crate::support::theme::asset(path, Some("shop"))
                .ok()
                .map(|url| ((*path).to_owned(), Value::from(url)))
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
}

fn bagisto_logo_url() -> Option<String> {
    crate::image_cache::url("bagisto.png", "logo").filter(|url| !url.is_empty())
}

fn root_view(page: &RootPage<'_>) -> laravel::Result<Html> {
    let core = core::try_current();
    let locale = translator::locale();
    let direction = core
        .as_ref()
        .and_then(|core| core.current_locale().map(|locale| locale.direction_str()))
        .unwrap_or("ltr");
    let dark = core.as_ref().is_some_and(|core| {
        core.request()
            .cookies
            .get("dark_mode")
            .is_some_and(|value| value == "1")
    });
    let config = |key: &str| core.as_ref().map(|core| core.config_str(key)).unwrap_or_default();
    let favicon = config("general.design.admin_logo.favicon");
    let favicon = if favicon.is_empty() {
        crate::support::theme::asset_url(&format!("{}/favicon.ico", assets::PANEL_BUILD))
    } else {
        crate::support::storage::url(&favicon)
    };
    let custom_css = config("general.content.custom_scripts.custom_css");
    let base_currency = core
        .as_ref()
        .and_then(|core| {
            core.base_currency()
                .map(|currency| serde_json::to_string(currency).unwrap_or_default())
        })
        .unwrap_or_else(|| "null".to_owned());
    let token = laravel::session::csrf_token().unwrap_or_default();
    let theme = theme()
        .map(|theme| format!(" data-theme=\"{}\"", assets::attr(&theme)))
        .unwrap_or_default();
    // Where the browser listens for broadcasts (notifications), when broadcasting is set up.
    let broadcasting = serde_json::to_value(crate::admin::broadcasting::client_config(
        &crate::admin::broadcasting::BroadcastingConfig::from_app(),
    ))
    .ok()
    .filter(|config| !config.is_null() && config != &Value::Bool(false))
    .map(|config| {
        format!(
            "<meta name=\"broadcasting\" content=\"{}\">\n",
            assets::attr(&config.to_string())
        )
    })
    .unwrap_or_default();

    let preload = bagisto_logo_url()
        .map(|url| format!("<link rel=\"preload\" as=\"image\" href=\"{}\">\n", assets::attr(&url)))
        .unwrap_or_default();

    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\" dir=\"{dir}\" class=\"{dark}\"{theme}>\n<head>\n\
         <meta charset=\"UTF-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta http-equiv=\"content-language\" content=\"{lang}\">\n\
         <meta name=\"base-url\" content=\"{base}\">\n\
         <meta name=\"csrf-token\" content=\"{token}\">\n\
         <meta name=\"currency\" content=\"{currency}\">\n\
         <meta name=\"generator\" content=\"Rusty Register\">\n\
         {broadcasting}\
         {preload}\
         <link rel=\"shortcut icon\" type=\"image/x-icon\" href=\"{favicon}\" sizes=\"16x16\">\n\
         {assets}{custom_css}{head}\n</head>\n<body class=\"h-full dark:bg-gray-950\">\n{body}\n</body>\n</html>\n",
        lang = assets::attr(&locale),
        dir = direction,
        dark = if dark { "dark" } else { "" },
        base = assets::attr(&laravel::url::to("/")),
        token = assets::attr(&token),
        currency = assets::attr(&base_currency),
        favicon = assets::attr(&favicon),
        broadcasting = broadcasting,
        assets = assets::head_tags()?,
        custom_css = if custom_css.trim().is_empty() {
            String::new()
        } else {
            format!("<style>{}</style>\n", custom_css.replace("</", "<\\/"))
        },
        head = page.head(),
        body = page.body(),
    );
    Ok(Html::raw(html))
}

const SHOP_LINES: &[&str] = &[
    "shop::app.products.view.type.booking",
    "shop::app.customers.account.orders.view.information.payment-method",
    "shop::app.checkout.onepage.address.proceed",
    "shop::app.checkout.onepage.address.save",
    "shop::app.checkout.onepage.address.save-address",
    "shop::app.checkout.onepage.summary.place-order",
];

/// The URL the runtime fetches its translations and routes from: versioned by the language
/// files and the route table, so the browser caches it until either changes.
#[must_use]
pub fn bootstrap_url(locale: &str) -> String {
    let path = routes::with_admin_prefix(&format!("/admin/panel/bootstrap/{locale}.json"));
    format!("{}?v={}", laravel::url::to(&path), bootstrap_version(locale))
}

fn bootstrap_version(locale: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let lang = laravel::config().app.resource_path("lang");
    let fallback = translator::fallback_locale();
    for namespace in ["admin", "shop"] {
        for language in [locale, fallback.as_str()] {
            std::fs::metadata(lang.join(namespace).join(format!("{language}.json")))
                .and_then(|meta| meta.modified())
                .ok()
                .hash(&mut hasher);
        }
    }
    SHOP_LINES.hash(&mut hasher);
    crate::support::core::config::admin_url().hash(&mut hasher);
    crate::routes::names::NAMED_ROUTES.hash(&mut hasher);
    env!("CARGO_PKG_VERSION").hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

/// `GET {admin}/panel/bootstrap/{locale}.json`: the translations of the panel's namespaces in
/// `locale` over the fallback locale, and every named route's URI pattern.
pub async fn bootstrap(Params(file): Params<String>) -> laravel::Result<Response> {
    let locale = file.trim_end_matches(".json");
    if locale.is_empty()
        || !locale
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        laravel::abort!(404);
    }
    let fallback = translator::fallback_locale();

    let mut messages = Map::new();
    let mut admin = translator::value_in("admin::app", &fallback).unwrap_or(Value::Null);
    if locale != fallback
        && let Some(own) = translator::value_in("admin::app", locale)
    {
        deep_merge(&mut admin, own);
    }
    messages.insert("admin::app".to_owned(), admin);
    // The few storefront lines the panel shows.
    let mut shop = Map::new();
    for &key in SHOP_LINES {
        shop.insert(key.to_owned(), Value::String(translator::trans_in(key, &[], locale)));
    }

    let mut named = Map::new();
    for (name, _, uri) in crate::routes::names::NAMED_ROUTES {
        let uri = if name.starts_with("admin.") {
            routes::with_admin_prefix(uri)
        } else {
            (*uri).to_owned()
        };
        named.insert((*name).to_owned(), Value::String(uri));
    }

    let body = json!({
        "locale": locale,
        "fallback_locale": fallback,
        "messages": messages,
        "lines": shop,
        "routes": named,
        "base_url": laravel::url::to("/"),
    });

    Ok(Json(body)
        .into_response()
        .with_headers([("cache-control", "public, max-age=31536000, immutable")]))
}

fn deep_merge(target: &mut Value, source: Value) {
    match (target, source) {
        (Value::Object(target), Value::Object(source)) => {
            for (key, value) in source {
                deep_merge(target.entry(key).or_insert(Value::Null), value);
            }
        }
        (target, source) => *target = source,
    }
}

/// The date range picker's presets, `Y-m-d` bounds with none reaching past today.
fn date_ranges() -> Value {
    let options = serde_json::to_value(crate::support::views::date_range::date_range_options(Some("Y-m-d")))
        .unwrap_or(Value::Null);
    let today = crate::support::php::now().strftime("%Y-%m-%d").to_string();
    let presets = options
        .as_array()
        .into_iter()
        .flatten()
        .map(|option| {
            let to = option["to"].as_str().unwrap_or_default();
            json!({
                "label": option["label"],
                "start": option["from"],
                "end": if to > today.as_str() { today.as_str() } else { to },
            })
        })
        .collect::<Vec<_>>();
    Value::Array(presets)
}

/// The sections packages add to the order detail screen's payment block, for `order` and the
/// signed-in admin: the `sections` prop of `admin.sales.orders.view`. Sections whose permission
/// the admin lacks, or that don't apply to the order, aren't resolved and never reach the page.
///
/// # Errors
///
/// When the order's payment can't be loaded, or a provider fails to resolve.
pub async fn order_payment_sections(order: &crate::models::sales::Order) -> laravel::Result<Vec<sections::Resolved>> {
    let Some(admin) = core::try_current().and_then(|core| section_admin(&core)) else {
        return Ok(Vec::new());
    };
    let payment_method = crate::models::sales::OrderPayment::query()
        .filter(crate::models::sales::OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?
        .map(|payment| payment.method);
    let context = sections::OrderContext {
        order: sections::OrderSummary {
            id: order.id,
            increment_id: order.increment_id.clone(),
            status: order.status.clone().unwrap_or_default(),
            payment_method,
            channel_id: order.channel_id,
            customer_email: order.customer_email.clone(),
            grand_total: order
                .grand_total
                .as_ref()
                .and_then(|total| total.to_f64())
                .unwrap_or_default(),
            base_grand_total: order
                .base_grand_total
                .as_ref()
                .and_then(|total| total.to_f64())
                .unwrap_or_default(),
            order_currency_code: order.order_currency_code.clone(),
            base_currency_code: order.base_currency_code.clone(),
        },
        admin,
    };
    let admin = context.admin.clone();
    sections::resolve(sections::ORDER_DETAILS_PAYMENT, &context, |key| admin.can(key)).await
}

/// Adds a package's routes to the admin panel: under the panel's prefix (`config('app.admin_url')`,
/// `/admin` by default), in the `web` group with its session and CSRF check, rendered with the
/// panel's Inertia middleware, and only for signed-in, active admins who passed two-factor
/// authentication. Call it from the package's service provider's `register`.
///
/// The core's ACL doesn't know a package's routes, so every handler checks the permission it
/// needs with [`authorize`], and the record it acts on itself (an order's payment method, say),
/// whatever the page it was linked from showed.
///
/// ```no_run
/// use laravel::prelude::*;
/// use rusty_register::admin_ui;
///
/// async fn capture(Params(order): Params<u32>) -> laravel::Result<Response> {
///     admin_ui::authorize("sales.invoices.create")?;
///     // … load order `order`, check it is this package's, act, then redirect back.
///     # let _ = order;
///     Ok(Redirect::back().into_response())
/// }
///
/// # fn register(app: &mut laravel::container::Registrar) {
/// admin_ui::admin_routes(app, |route| {
///     route.post("/acme-pay/orders/{order}/capture", capture);
/// });
/// # }
/// ```
pub fn admin_routes(
    app: &mut laravel::container::Registrar,
    routes: impl FnOnce(&mut laravel::routing::Router) + 'static,
) {
    let admin_url = app
        .config()
        .section::<crate::config::bagisto::Bagisto>()
        .admin_url
        .clone();
    app.routing().web(move |route| {
        let prefix = format!("/{}", admin_url.trim_matches('/'));
        let prefix = if prefix == "/" { String::new() } else { prefix };
        route
            .prefix(&prefix)
            .middleware(crate::http::middleware::maintenance::prevent_requests_during_maintenance)
            .middleware(middleware())
            .middleware(crate::http::middleware::admin::package_bouncer)
            .middleware(crate::http::middleware::admin::no_cache)
            .group(routes);
    });
}

/// The signed-in admin, when their role grants the ACL permission `permission` (such as
/// `sales.orders.view`): what a package's admin handler calls before it reads or changes
/// anything.
///
/// # Errors
///
/// A 403 when no admin is signed in or their role doesn't grant `permission`.
pub fn authorize(permission: &str) -> laravel::Result<sections::AdminSummary> {
    match core::try_current().and_then(|core| section_admin(&core)) {
        Some(admin) if admin.can(permission) => Ok(admin),
        _ => Err(laravel::abort(403)),
    }
}
