//! The template helpers that stand in for Bagisto's Blade helpers and directives.
//!
//! Converted Blade templates call these with the PHP names they had, so `core()->getConfigData('x')`
//! becomes `core().getConfigData("x")`.

mod breadcrumbs;
pub mod cart;
pub(crate) mod channel;
mod collection;
mod components;
pub(crate) mod core_object;
pub mod countries;
mod customer;
pub(crate) mod date_range;
pub mod fpc;
pub mod helpers;
mod lang;
mod menu_object;
pub mod order_data;
pub mod pagination;
pub mod paypal;
mod preg;
pub mod product_image;
pub mod product_view;
mod relation;
pub mod rma_data;
pub mod section_object;
pub mod section_repository;
mod seo;
pub mod shop;
mod stacks;
pub mod system_config;
pub mod toolbar_object;
mod translatable_object;
pub mod withdrawal_data;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::sync::Arc;

use minijinja::value::{Kwargs, Object, Rest, Value, ValueKind, from_args};
use minijinja::{Environment, Error, ErrorKind, State};

use crate::models::sales::Invoice;
use crate::support::core::{config, sanitizer};
use crate::support::{routes, theme, translator};

pub use core_object::CoreObject;

/// Registers the Bagisto helpers on the MiniJinja environment.
pub fn configure(env: &mut Environment<'static>) {
    env.set_formatter(echo);
    env.set_path_join_callback(|name, parent| {
        if !name.starts_with("shop.") && !name.starts_with("shop::") {
            return name.into();
        }
        let canonical = view_name(name);
        let resolved = resolve_shop_view(&canonical);
        // An override can extend its original by referring to the canonical name.
        if resolved == parent && resolved != canonical {
            return canonical.into();
        }
        compose_names(&canonical, &resolved);
        resolved.into()
    });

    // PHP's `session()` reads the (unstarted, empty) store on a route outside the `web` group,
    // such as the image cache's, whose error pages render the flash group.
    let session = env
        .globals()
        .find(|(name, _)| *name == "session")
        .map(|(_, session)| session);
    if let Some(session) = session {
        env.add_function(
            "session",
            move |state: &State, args: Rest<Value>| -> Result<Value, Error> {
                if state.lookup("laravel::session").is_none() {
                    return Ok(Value::from(()));
                }

                session.call(state, &args)
            },
        );
    }

    // `$errors->has('options.*.swatch_value')`: Laravel's message bag reads a field with a `*` as
    // a pattern over its keys (`Str::is`), and Bagisto's forms ask for errors that way.
    let error = env.globals().find(|(name, _)| *name == "error").map(|(_, error)| error);
    if let Some(error) = error {
        env.add_function(
            "error",
            move |state: &State, args: Rest<Value>| -> Result<Value, Error> {
                let Some(pattern) = args.first().and_then(Value::as_str).filter(|field| field.contains('*')) else {
                    return error.call(state, &args);
                };

                let matched = match state.lookup("errors") {
                    Some(errors) => errors
                        .try_iter()?
                        .filter_map(|key| key.as_str().map(str::to_owned))
                        .find(|key| matches_wildcard(pattern, key)),
                    None => None,
                };

                match matched {
                    Some(key) => {
                        let mut args = args.0.clone();
                        args[0] = Value::from(key);
                        error.call(state, &args)
                    }
                    None => Ok(Value::from(())),
                }
            },
        );
    }

    env.add_function("trans", trans);
    env.add_function("__", trans_line);
    env.add_function("trans_choice", trans_choice);
    env.add_function("route", route);
    env.add_function("core", || Value::from_object(CoreObject));
    env.add_function("config", config_value);
    env.add_function("app_locale", translator::locale);
    env.add_function("storage_url", storage_url);
    env.add_function("storage_exists", |path: Value| storage_get(path).is_some());
    env.add_function("storage_mime_type", storage_mime_type);
    env.add_function("storage_get", |path: Value| storage_get(path).map(Value::from_bytes));
    env.add_function("invoice_has_payment_term", Invoice::has_payment_term);
    env.add_function("invoice_formatted_payment_term", Invoice::formatted_payment_term);
    env.add_function("carousel_images", carousel_images);
    env.add_function("bagisto_theme_storage", || Value::from_object(ThemeStorage));
    env.add_function("bagisto_asset", bagisto_asset);
    env.add_function("bagisto_vite", bagisto_vite);
    env.add_function("view_render_event", view_render_event);
    env.add_function("php_todo", php_todo);
    env.add_function("lang_get", lang::lang_get);
    env.add_function("payment_additional_details", payment_additional_details);
    env.add_function("captcha_render", customer::captcha_render);
    env.add_function("captcha_render_js", customer::captcha_render_js);
    env.add_function("full_page_cache_will_cache", fpc::full_page_cache_will_cache);
    env.add_function("breadcrumbs_trail", breadcrumbs::breadcrumbs_trail);
    env.add_function("product_image", product_image::product_image);
    env.add_function("product_video", product_image::product_video);
    env.add_function("cart_get_cart", cart::cart_get_cart);
    env.add_function("cart_get_errors", cart::cart_get_errors);
    env.add_function("section_objects", section_object::section_objects);
    env.add_function("section_repository", section_repository::section_repository);
    env.add_function("system_config", system_config::system_config);
    env.add_function("view_exists", system_config::view_exists);
    env.add_function("footer_link_columns", section_repository::footer_link_columns);
    env.add_function("clean_content", section_repository::clean_content);
    env.add_function("seo_category_json_ld", seo::seo_category_json_ld);
    env.add_function("toolbar_object", toolbar_object::toolbar_object);
    env.add_function("date_range_options", date_range::date_range_options);
    env.add_function("clean_content", |content: Value| {
        crate::support::core::clean_content::clean_content(&display(&content))
    });
    env.add_global("paypalStandard", Value::from_object(paypal::PaypalStandard));

    env.add_function("request", |args: Rest<Value>| -> Result<Value, Error> {
        if args.is_empty() {
            return Ok(Value::from_object(helpers::RequestObject));
        }
        let (key, default): (Option<&str>, Option<Value>) = minijinja::value::from_args(&args)?;
        helpers::request_input(key, default)
    });
    env.add_function("request_input", helpers::request_input);
    env.add_function("request_query", helpers::request_query);
    env.add_function("request_has", helpers::request_has);
    env.add_function("request_is", helpers::request_is);
    env.add_function("route_is", helpers::route_is);
    env.add_function("current_route_name", helpers::current_route_name);
    env.add_function("url_current", helpers::url_current);
    env.add_function("url_full", helpers::url_full);
    env.add_function("url_previous", helpers::url_previous);
    env.add_function("auth_check", helpers::auth_check);
    env.add_function("auth_user", helpers::auth_user);
    env.add_function("bouncer", || Value::from_object(helpers::Bouncer));
    env.add_function("now", helpers::now);
    env.add_function("carbon_parse", helpers::carbon_parse);
    env.add_function("date", helpers::date);
    env.add_function("class_list", helpers::class_list);
    env.add_function("data_get", helpers::data_get);
    env.add_function("array_merge", helpers::array_merge);
    env.add_function("http_build_query", helpers::http_build_query);
    env.add_function("asset_url", helpers::asset_url);
    env.add_function("is_admin_request", helpers::is_admin_request);
    env.add_function("rand", helpers::rand);
    env.add_function("translatable", translatable);
    env.add_function("range", helpers::range);
    env.add_function("pagination_links", pagination::pagination_links);
    env.add_function("max", helpers::max);
    env.add_function("min", helpers::min);

    env.add_function("component", components::component);
    env.add_function("push", stacks::push);
    env.add_function("push_once", stacks::push_once);
    env.add_function("prepend", stacks::prepend);
    env.add_function("stack", stacks::stack);
    env.add_function("section", stacks::section);
    env.add_function("yield_section", stacks::yield_section);
    env.add_function("render_once", stacks::render_once);

    env.add_filter("truthy", |value: Value| is_truthy(&value));
    env.add_filter("if_null", if_null);
    env.add_function("ai_models_for_providers", ai_models_for_providers);
    env.add_function("menu", menu_object::menu);
    env.add_function("image_url", |path: &str, template: &str| {
        Value::from(crate::image_cache::url(path, template))
    });
    env.add_function("broadcasting_client_config", || {
        Value::from_serialize(crate::admin::broadcasting::client_config(
            &crate::admin::broadcasting::BroadcastingConfig::from_app(),
        ))
    });
    env.add_filter("safe", safe);
    env.add_filter("json_encode", json_encode);
    env.add_filter("base64_encode", base64_encode);
    env.add_filter("php_values", helpers::php_values);
    env.add_filter("php_array", helpers::php_array);
    env.add_filter("values_list", helpers::php_values);
    env.add_filter("php_items", helpers::php_items);
    env.add_filter("php_first", collection::php_first);
    env.add_filter("basename", helpers::basename);
    env.add_filter("preg_replace", preg::preg_replace);
    env.add_filter("ucfirst", helpers::ucfirst);
    env.add_filter("ucwords", helpers::ucwords);
    env.add_filter("nl2br", helpers::nl2br);
    env.add_filter("wordwrap", helpers::wordwrap);
    env.add_filter("striptags", helpers::striptags);
    env.add_filter("addslashes", helpers::addslashes);
    env.add_filter("stripcslashes", helpers::stripcslashes);
    env.add_filter("urlencode", helpers::urlencode);
    env.add_filter("urldecode", helpers::urldecode);
    env.add_filter("truncate", helpers::truncate);
    env.add_filter("number_format", helpers::number_format);
    env.add_filter("php_number", helpers::php_number);
    // `(string) $value`: null and false are empty, true is "1", floats print as PHP prints them.
    env.add_filter("php_string", |value: Value| display(&value));
    env.add_filter("substr", helpers::substr);
    env.add_filter("json_decode", helpers::json_decode);
    env.add_filter("bracketed_errors", helpers::bracketed_errors);
    env.add_test("truthy", |value: Value| is_truthy(&value));
}

/// `trans($key, $replace)`. `@lang` prints it unescaped, so converted templates add `|safe`.
/// `trans($key, $replace)`, or the translator itself without a key.
fn trans(key: Option<&str>, replace: Option<Value>) -> Result<Value, Error> {
    match key {
        Some(key) => Ok(Value::from(trans_line(key, replace)?)),
        None => Ok(Value::from_object(lang::Translator)),
    }
}

fn trans_line(key: &str, replace: Option<Value>) -> Result<String, Error> {
    let pairs = replacements(replace)?;
    let pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    Ok(translator::trans(key, &pairs))
}

/// `payment()->getAdditionalDetails($method)`: the method's instructions (a money transfer's
/// mailing address), titled, or an empty list when it has none.
fn payment_additional_details(method: Option<Value>) -> Result<Value, Error> {
    let core = crate::support::core::try_current().ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            "payment_additional_details() needs the core_context middleware or core::load() before rendering",
        )
    })?;
    let method = method.map(|method| display(&method)).unwrap_or_default();

    Ok(Value::from_serialize(crate::payment::additional_details_in(
        &core, &method,
    )))
}

fn trans_choice(key: &str, count: f64, replace: Option<Value>) -> Result<String, Error> {
    let pairs = replacements(replace)?;
    let pairs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    Ok(translator::trans_choice(key, count, &pairs))
}

fn replacements(replace: Option<Value>) -> Result<Vec<(String, String)>, Error> {
    let Some(replace) = replace.filter(|value| !value.is_undefined() && !value.is_none()) else {
        return Ok(Vec::new());
    };

    let mut pairs = Vec::new();
    for key in replace.try_iter()? {
        let value = replace.get_item(&key)?;
        pairs.push((key.to_string(), display(&value)));
    }
    Ok(pairs)
}

/// `route($name, $parameters, $absolute)`: a scalar or list fills placeholders in order, a map
/// fills them by name and adds the rest as the query string.
fn route(name: &str, parameters: Option<Value>, absolute: Option<bool>) -> Result<String, Error> {
    let mut params = Vec::new();

    if let Some(parameters) = parameters.filter(|value| !value.is_undefined() && !value.is_none()) {
        match parameters.kind() {
            minijinja::value::ValueKind::Map => {
                for key in parameters.try_iter()? {
                    let value = parameters.get_item(&key)?;
                    match key.as_i64() {
                        Some(_) => params.push(routes::Param::Positional(display(&value))),
                        None => params.push(routes::Param::Named(key.to_string(), display(&value))),
                    }
                }
            }
            minijinja::value::ValueKind::Seq => {
                for value in parameters.try_iter()? {
                    params.push(routes::Param::Positional(display(&value)));
                }
            }
            _ => params.push(routes::Param::Positional(display(&parameters))),
        }
    }

    let result = if absolute == Some(false) {
        routes::path(name, params)
    } else {
        routes::url(name, params)
    };
    result.map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
}

/// `config($key, $default)` for Laravel's `app.*` settings and Bagisto's configuration files.
fn config_value(key: &str, default: Option<Value>) -> Value {
    let app = laravel::config();
    let found = match key {
        "app.name" => Some(Value::from(app.app.name.clone())),
        "app.url" => Some(Value::from(app.app.url.clone())),
        "app.locale" => Some(Value::from(translator::default_locale())),
        "app.fallback_locale" => Some(Value::from(translator::fallback_locale())),
        "app.admin_url" => Some(Value::from(config::admin_url())),
        "app.currency" => Some(Value::from(config::app_currency())),
        "app.channel" => Some(Value::from(config::app_channel())),
        _ => config::get(key).map(Value::from_serialize),
    };

    found.or(default).unwrap_or(Value::from(()))
}

/// A model a handler passed as data, with its `translations`, as the translatable model views
/// call `translate($locale)` on.
fn translatable(model: Value) -> Result<Value, minijinja::Error> {
    let serde_json::Value::Object(mut attributes) = serde_json::to_value(&model)
        .map_err(|error| minijinja::Error::new(minijinja::ErrorKind::InvalidOperation, error.to_string()))?
    else {
        return Ok(model);
    };

    let translations = match attributes.remove("translations") {
        Some(serde_json::Value::Array(translations)) => translations
            .into_iter()
            .filter_map(|translation| match translation {
                serde_json::Value::Object(translation) => Some(translation),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };

    Ok(translatable_object::TranslatableObject::new(attributes, translations).into_value())
}

/// `Storage::url($path)` on the public disk.
fn storage_url(path: Option<Value>) -> String {
    crate::support::storage::url(&path.map(|path| display(&path)).unwrap_or_default())
}

/// `Storage::get($path)` on the default disk, `None` when the file is missing.
fn storage_get(path: Value) -> Option<Vec<u8>> {
    crate::support::storage::get_now(&display(&path))
}

/// `Storage::mimeType($path)`: the type the file's contents show, as Flysystem's finfo detector
/// reads it. Safe to print, as `/` needs no escaping in HTML.
fn storage_mime_type(path: Value) -> Value {
    storage_get(path).map_or(Value::from(()), |contents| {
        Value::from_safe_string(sanitizer::mime_type(&contents))
    })
}

/// PHP's `base64_encode`, safe to print: the alphabet's `+`, `/` and `=` need no escaping in HTML.
fn base64_encode(value: Value) -> Value {
    let encoded = match value.as_bytes() {
        Some(bytes) => STANDARD.encode(bytes),
        None => STANDARD.encode(display(&value)),
    };

    Value::from_safe_string(encoded)
}

/// The `@php` block of `shop::components.carousel`: the carousel's images that resolve to a
/// stored file, each with its link, url, `srcset` and the url to preload.
fn carousel_images(options: Value) -> Result<Value, Error> {
    let images = options
        .get_attr("images")
        .ok()
        .filter(|images| !images.is_undefined() && !images.is_none());

    let mut carousel_images = Vec::new();

    let Some(images) = images else {
        return Ok(Value::from(carousel_images));
    };

    for image in images.try_iter()? {
        let image: serde_json::Value =
            serde_json::to_value(&image).map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

        let path = image["image"].as_str().map(str::to_owned);
        let resolved = crate::support::theme_storage::image_urls_now(path.as_deref())
            .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

        let Some(resolved) = resolved else {
            continue;
        };

        let size = |name: &str| {
            resolved
                .srcset
                .iter()
                .find(|(size, _)| size == name)
                .and_then(|(_, url)| url.clone())
                .unwrap_or_default()
        };
        let url = resolved.url.clone().unwrap_or_default();

        let link = match image["link"].as_str().filter(|link| !link.trim().is_empty()) {
            Some(link) => serde_json::Value::from(laravel::url::to(link)),
            None => serde_json::Value::Null,
        };

        let mut merged = match image {
            serde_json::Value::Object(map) => map,
            _ => serde_json::Map::new(),
        };
        merged.insert("link".to_owned(), link);
        merged.insert(
            "srcset".to_owned(),
            format!(
                "{url} 1920w, {} 1280w, {} 1024w, {} 768w",
                size("large"),
                size("medium"),
                size("small")
            )
            .into(),
        );
        merged.insert("preload".to_owned(), size("small").into());
        merged.insert("url".to_owned(), url.into());

        carousel_images.push(Value::from_serialize(serde_json::Value::Object(merged)));
    }

    Ok(Value::from(carousel_images))
}

/// `bagisto_theme_storage()` in the views.
#[derive(Debug)]
struct ThemeStorage;

impl Object for ThemeStorage {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "resolveMarkup" => {
                let (markup,): (Option<Value>,) = from_args(args)?;
                let markup = markup.filter(|markup| !markup.is_none() && !markup.is_undefined());

                crate::support::theme_storage::resolve_markup_now(markup.map(|markup| display(&markup)).as_deref())
                    .map(Value::from)
                    .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("bagisto_theme_storage()->{method}() is not ported yet"),
            )),
        }
    }
}

/// Port of `Illuminate\Support\Facades\Blade::render('<x-{name} ... />', $data)`: the HTML a
/// Blade component renders with the given props.
pub fn render_component(name: &str, data: serde_json::Value) -> laravel::Result<String> {
    let html = laravel::view::view(
        "core.blade.render-component",
        serde_json::json!({ "component_name": name, "component_data": data }),
    )
    .render()?;

    Ok(html.as_str().to_owned())
}

type Composer = std::sync::Arc<dyn Fn() + Send + Sync>;

static COMPOSERS: std::sync::RwLock<Vec<(Vec<String>, Composer)>> = std::sync::RwLock::new(Vec::new());

/// Port of `Illuminate\Support\Facades\View::composer($views, $callback)`: runs the callback each
/// time one of the views renders, for the rest of the application's life.
pub fn composer(views: &[&str], callback: impl Fn() + Send + Sync + 'static) {
    COMPOSERS
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push((
            views.iter().map(|view| view_name(view)).collect(),
            std::sync::Arc::new(callback),
        ));
}

/// Runs the composers of the view, as Laravel does before rendering it. The views render with no
/// hook of their own, so the handlers rendering a composed view call this through [`composed`].
pub fn compose(view: &str) {
    let view = view_name(view);

    let composers: Vec<Composer> = COMPOSERS
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|(views, _)| views.contains(&view))
        .map(|(_, callback)| std::sync::Arc::clone(callback))
        .collect();

    for callback in composers {
        callback();
    }
}

/// `view($name, $data)` with the view's composers run.
pub fn composed(name: &str, data: impl serde::Serialize) -> laravel::view::View {
    let canonical = view_name(name);
    let resolved = resolve_shop_view(&canonical);
    composed_as(&canonical, &resolved, data)
}

pub(crate) fn composed_as(name: &str, resolved: &str, data: impl serde::Serialize) -> laravel::view::View {
    compose_names(name, resolved);
    laravel::view::view(resolved, data)
}

fn compose_names(name: &str, resolved: &str) {
    compose(name);
    if name != resolved {
        compose(resolved);
    }
}

fn composed_template<'a>(env: &'a Environment<'_>, name: &str) -> Result<minijinja::Template<'a, 'a>, Error> {
    let canonical = view_name(name);
    let resolved = resolve_shop_view(&canonical);
    let template = env.get_template(&resolved)?;
    compose_names(&canonical, &resolved);
    Ok(template)
}

/// The identified storefront template in the current request's theme, with the original as fallback.
pub fn resolve_shop_view(name: &str) -> String {
    let canonical = view_name(name);
    theme_override(&canonical).unwrap_or(canonical)
}

pub(crate) fn theme_override(name: &str) -> Option<String> {
    let relative = name.strip_prefix("shop.")?;
    if relative.starts_with("themes.") || laravel::context::Context::current().is_none() {
        return None;
    }
    let (panel, theme) = theme::current_theme();
    if panel != "shop"
        || theme.is_empty()
        || !theme
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
    {
        return None;
    }
    let candidate = format!("shop.themes.{theme}.{relative}");
    laravel::view::exists(&candidate).then_some(candidate)
}

fn bagisto_asset(path: &str, namespace: Option<&str>) -> Result<String, Error> {
    theme::asset(path, namespace).map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
}

fn bagisto_vite(entries: Value, namespace: Option<&str>) -> Result<Value, Error> {
    let entries: Vec<String> = match entries.as_str() {
        Some(entry) => vec![entry.to_owned()],
        None => entries.try_iter()?.map(|entry| entry.to_string()).collect(),
    };

    theme::vite_tags(&entries, namespace)
        .map(Value::from_safe_string)
        .map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))
}

/// `view_render_event($name, $params)`: the markup that listeners add at an extension point.
fn view_render_event(state: &State, name: &str, params: Option<Value>) -> Result<Value, Error> {
    let params = params.unwrap_or_else(|| Value::from(()));
    let json = serde_json::to_value(&params).unwrap_or(serde_json::Value::Null);

    let mut html = String::new();
    for template in theme::render_templates(name, &json) {
        match template {
            theme::RenderTemplate::Html(markup) => html.push_str(&markup),
            theme::RenderTemplate::View(view) => {
                let template = composed_template(state.env(), &view)?;
                html.push_str(&template.render(&params)?);
            }
        }
    }

    Ok(Value::from_safe_string(html))
}

/// A Blade view name (`admin::users.sessions.create`) as a view of this application
/// (`admin.users.sessions.create`).
pub fn view_name(blade: &str) -> String {
    blade.replace("::", ".")
}

/// Marks a PHP expression the converter couldn't translate. Rendering it is an error, so a page
/// that still relies on unported PHP fails loudly in its tests.
fn php_todo(code: &str, _rest: Rest<Value>) -> Result<Value, Error> {
    Err(Error::new(ErrorKind::InvalidOperation, format!("unported PHP: {code}")))
}

fn json_encode(value: Value, kwargs: Kwargs) -> Result<Value, Error> {
    kwargs.assert_all_used()?;
    let json =
        serde_json::to_string(&value).map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;
    Ok(Value::from(php_json_escape(&json)))
}

/// PHP's `json_encode` escapes `/` and non-ASCII characters by default.
fn php_json_escape(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    for character in json.chars() {
        match character {
            '/' => out.push_str("\\/"),
            character if (character as u32) > 0x7f => {
                let mut buffer = [0u16; 2];
                for unit in character.encode_utf16(&mut buffer) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            character => out.push(character),
        }
    }
    out
}

/// `{!! $value !!}`: printed unescaped, `null` as nothing and booleans as PHP prints them.
/// PHP's `$value ?? $default` for a value a method returned: `default` when it is null.
fn if_null(value: Value, default: Value) -> Value {
    if value.is_undefined() || value.is_none() {
        default
    } else {
        value
    }
}

/// `AiProvider::modelsForProviders($enabledProviders, $type)`.
fn ai_models_for_providers(providers: Value, kind: &str) -> Result<Value, Error> {
    let mut enabled = Vec::new();
    for provider in providers.try_iter()? {
        enabled.push(display(&provider));
    }
    Ok(Value::from_serialize(crate::magic_ai::provider::models_for_providers(
        &enabled,
        kind == "image",
    )))
}

fn safe(value: Value) -> Value {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Value::from_safe_string(String::new()),
        ValueKind::Bool | ValueKind::String | ValueKind::Number => Value::from_safe_string(display(&value)),
        _ => value,
    }
}

/// Blade's `{{ }}`: `false` echoes as nothing and `true` as `1`, where the framework's formatter
/// prints `false` and `true` (a Vue prop given `is-active="false"` reads as true). Everything else
/// is printed as the framework prints it: nothing for null, strings and attribute bags through its
/// `escape` filter, other values escaped by MiniJinja.
fn echo(out: &mut minijinja::Output<'_>, state: &State<'_, '_>, value: &Value) -> Result<(), Error> {
    if value.is_none() {
        return Ok(());
    }
    if value.kind() == ValueKind::Bool {
        return Ok(out.write_str(&display(value))?);
    }
    if state.auto_escape() != minijinja::AutoEscape::Html || value.is_safe() {
        return minijinja::escape_formatter(out, state, value);
    }
    match value.kind() {
        ValueKind::String | ValueKind::Plain => {
            let escaped = state.apply_filter("escape", std::slice::from_ref(value))?;
            Ok(out.write_str(&escaped.to_string())?)
        }
        _ => minijinja::escape_formatter(out, state, value),
    }
}

/// PHP truthiness of a template value.
pub fn is_truthy(value: &Value) -> bool {
    if let Some(text) = value.as_str() {
        return !text.is_empty() && text != "0";
    }
    value.is_true()
}

/// How PHP prints a value: `null` and `false` are empty, `true` is `1`.
pub fn display(value: &Value) -> String {
    if value.is_none() || value.is_undefined() {
        return String::new();
    }
    if value.kind() == ValueKind::Bool {
        return if value.is_true() { "1".to_owned() } else { String::new() };
    }
    // An integral float (`10.0 - 0.0`) converts to an integer too, but PHP prints it as a float.
    if value.kind() == ValueKind::Number
        && !value.is_integer()
        && let Ok(number) = f64::try_from(value.clone())
    {
        return crate::support::php::float_to_string(number);
    }
    value.to_string()
}

/// `Str::is($pattern, $value)`: `*` stands for any run of characters, dots included.
fn matches_wildcard(pattern: &str, value: &str) -> bool {
    let pattern = format!("^{}$", regex::escape(pattern).replace(r"\*", ".*"));

    regex::Regex::new(&pattern).is_ok_and(|pattern| pattern.is_match(value))
}
