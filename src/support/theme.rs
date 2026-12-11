//! Port of Bagisto's Theme package helpers: `bagisto_asset`, `@bagistoVite` and
//! `view_render_event`.
//!
//! Bagisto ships each panel's assets as a prebuilt Vite bundle under `public/themes/<panel>/<theme>/build`.
//! Tags and URLs follow `Illuminate\Foundation\Vite` so the markup matches the PHP application.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock, RwLock};

use serde_json::Value;

use crate::support::core::{self, config};

/// The Vite settings of a theme or of a `bagisto-vite.viters` namespace.
#[derive(Debug, Clone)]
pub struct Viter {
    pub build_directory: String,
    pub package_assets_directory: String,
}

/// The viter of `namespace`, or of the current panel's active theme when `namespace` is `None`.
///
/// The admin panel's assets are the panel build (`public/themes/admin/panel`), whatever an
/// application's published `bagisto-vite` or `themes` configuration still names.
pub fn viter(namespace: Option<&str>) -> laravel::Result<Viter> {
    let namespace = namespace.filter(|namespace| !namespace.is_empty());
    if namespace == Some("admin") || (namespace.is_none() && current_theme().0 == "admin") {
        return Ok(Viter {
            build_directory: crate::admin_ui::assets::PANEL_BUILD.to_owned(),
            package_assets_directory: "resources/themes/admin/assets".to_owned(),
        });
    }

    let vite = match namespace {
        Some(namespace) => config::get(&format!("bagisto-vite.viters.{namespace}"))
            .ok_or_else(|| laravel::Error::msg(format!("Viter not found: {namespace}")))?,
        None => {
            let (panel, theme) = current_theme();
            config::get(&format!("themes.{panel}.{theme}.vite"))
                .ok_or_else(|| laravel::Error::msg(format!("Theme not found: {theme}")))?
        }
    };

    Ok(Viter {
        build_directory: vite["build_directory"]
            .as_str()
            .unwrap_or_default()
            .trim_matches('/')
            .to_owned(),
        package_assets_directory: vite["package_assets_directory"]
            .as_str()
            .unwrap_or_default()
            .trim_matches('/')
            .to_owned(),
    })
}

/// The panel (`admin` or `shop`) and theme code of the current request.
pub fn current_theme() -> (&'static str, String) {
    let current = core::try_current();

    if current.as_ref().is_some_and(|core| core.is_admin_request())
        && laravel::context::get_hidden::<bool>("blog.storefront_preview") != Some(true)
    {
        let theme = config::get("themes.admin-default")
            .and_then(Value::as_str)
            .unwrap_or("default");
        return ("admin", theme.to_owned());
    }

    let default = config::get("themes.shop-default")
        .and_then(Value::as_str)
        .unwrap_or("default")
        .to_owned();
    let channel_theme = current
        .as_ref()
        .and_then(|core| core.current_channel().and_then(|channel| channel.theme.clone()))
        .filter(|theme| config::get(&format!("themes.shop.{theme}")).is_some());

    ("shop", channel_theme.unwrap_or(default))
}

/// `bagisto_asset($path, $namespace)`: the built URL of a file under the theme's assets.
pub fn asset(path: &str, namespace: Option<&str>) -> laravel::Result<String> {
    let viter = viter(namespace)?;
    let source = format!("{}/{}", viter.package_assets_directory, path.trim_matches('/'));
    let manifest = manifest(&viter.build_directory)?;
    let chunk = chunk(&manifest, &source)?;

    Ok(asset_url(&format!("{}/{}", viter.build_directory, file_of(chunk))))
}

/// `Vite::useHotFile($hotFile)->useBuildDirectory($buildDirectory)->asset($asset)`: the asset on
/// the Vite dev server while the hot file exists, else its file in the build's manifest, failing
/// when the manifest does not list it. A relative hot file is under the public directory.
pub fn vite_asset(hot_file: &str, build_directory: &str, asset: &str) -> laravel::Result<String> {
    let hot_file = laravel::config().app.public_path(hot_file);

    if hot_file.is_file() {
        let server = std::fs::read_to_string(&hot_file)?;

        return Ok(format!("{}/{asset}", server.trim_end()));
    }

    let build_directory = build_directory.trim_matches('/');
    let manifest = manifest(build_directory)?;

    Ok(asset_url(&format!(
        "{build_directory}/{}",
        file_of(chunk(&manifest, asset)?)
    )))
}

/// `@bagistoVite([...])`: the preload, stylesheet and script tags of the entry points.
pub fn vite_tags(entries: &[String], namespace: Option<&str>) -> laravel::Result<String> {
    let viter = viter(namespace)?;
    let manifest = manifest(&viter.build_directory)?;
    let build = &viter.build_directory;

    let mut tags: Vec<String> = Vec::new();
    let mut preloads: Vec<String> = Vec::new();

    for entry in entries {
        let chunk = chunk(&manifest, entry)?;
        preloads.push(asset_url(&format!("{build}/{}", file_of(chunk))));

        for import in resolve_imports(&manifest, chunk) {
            let Some(imported) = manifest.get(&import) else {
                continue;
            };
            preloads.push(asset_url(&format!("{build}/{}", file_of(imported))));

            for css in css_of(imported) {
                let url = asset_url(&format!("{build}/{css}"));
                preloads.push(url.clone());
                tags.push(tag(&url));
            }
        }

        tags.push(tag(&asset_url(&format!("{build}/{}", file_of(chunk)))));

        for css in css_of(chunk) {
            let url = asset_url(&format!("{build}/{css}"));
            preloads.push(url.clone());
            tags.push(tag(&url));
        }
    }

    let tags = unique(tags);
    let (stylesheets, scripts): (Vec<String>, Vec<String>) = tags.into_iter().partition(|tag| tag.starts_with("<link"));

    let mut preloads = unique(preloads);
    preloads.sort_by_key(|url| !is_css(url));

    let mut html: String = preloads.iter().map(|url| preload_tag(url)).collect();
    html.push_str(&stylesheets.concat());
    html.push_str(&scripts.concat());
    Ok(html)
}

/// Laravel's `asset()`: the URL of a public file.
pub fn asset_url(path: &str) -> String {
    laravel::url::to(&format!("/{}", path.trim_start_matches('/')))
}

type Manifest = serde_json::Map<String, Value>;

static MANIFESTS: OnceLock<RwLock<HashMap<String, Arc<Manifest>>>> = OnceLock::new();

fn manifest(build_directory: &str) -> laravel::Result<Arc<Manifest>> {
    let cache = MANIFESTS.get_or_init(RwLock::default);
    if let Some(manifest) = cache
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(build_directory)
    {
        return Ok(Arc::clone(manifest));
    }

    let path = laravel::config()
        .app
        .base_path
        .join("public")
        .join(build_directory)
        .join("manifest.json");
    let contents = std::fs::read_to_string(&path)
        .map_err(|_| laravel::Error::msg(format!("Vite manifest not found at: {}", path.display())))?;
    let manifest: Manifest = serde_json::from_str(&contents)
        .map_err(|error| laravel::Error::msg(format!("Invalid Vite manifest {}: {error}", path.display())))?;
    let manifest = Arc::new(manifest);

    cache
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(build_directory.to_owned(), Arc::clone(&manifest));
    Ok(manifest)
}

fn chunk<'a>(manifest: &'a Manifest, file: &str) -> laravel::Result<&'a Value> {
    manifest
        .get(file)
        .ok_or_else(|| laravel::Error::msg(format!("Unable to locate file in Vite manifest: {file}.")))
}

fn file_of(chunk: &Value) -> &str {
    chunk["file"].as_str().unwrap_or_default()
}

fn css_of(chunk: &Value) -> Vec<&str> {
    chunk["css"]
        .as_array()
        .map(|css| css.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

fn resolve_imports(manifest: &Manifest, chunk: &Value) -> Vec<String> {
    fn walk(manifest: &Manifest, chunk: &Value, seen: &mut Vec<String>, imports: &mut Vec<String>) {
        for import in chunk["imports"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if seen.iter().any(|seen| seen == import) {
                continue;
            }
            seen.push(import.to_owned());
            imports.push(import.to_owned());
            if let Some(imported) = manifest.get(import) {
                walk(manifest, imported, &mut seen.clone(), imports);
            }
        }
    }

    let mut imports = Vec::new();
    walk(manifest, chunk, &mut Vec::new(), &mut imports);
    imports
}

fn is_css(url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url);
    [
        ".css", ".less", ".sass", ".scss", ".styl", ".stylus", ".pcss", ".postcss",
    ]
    .iter()
    .any(|extension| path.ends_with(extension))
}

fn tag(url: &str) -> String {
    if is_css(url) {
        format!(r#"<link rel="stylesheet" href="{url}" />"#)
    } else {
        format!(r#"<script type="module" src="{url}"></script>"#)
    }
}

fn preload_tag(url: &str) -> String {
    if is_css(url) {
        format!(r#"<link rel="preload" as="style" href="{url}" />"#)
    } else {
        format!(r#"<link rel="modulepreload" as="script" href="{url}" />"#)
    }
}

fn unique(items: Vec<String>) -> Vec<String> {
    let mut seen = Vec::with_capacity(items.len());
    for item in items {
        if !seen.contains(&item) {
            seen.push(item);
        }
    }
    seen
}

/// A listener of a `view_render_event`, as Bagisto's `ViewRenderEventManager::addTemplate`.
#[derive(Debug, Clone)]
pub enum RenderTemplate {
    /// A view rendered with the event's parameters.
    View(String),
    /// Markup added as it is.
    Html(String),
}

type RenderListener = Arc<dyn Fn(&Value) -> Vec<RenderTemplate> + Send + Sync>;

static RENDER_LISTENERS: OnceLock<RwLock<HashMap<String, Vec<RenderListener>>>> = OnceLock::new();

/// The listeners Bagisto's packages register in their service providers.
fn package_listeners() -> RwLock<HashMap<String, Vec<RenderListener>>> {
    let tracer: RenderListener = Arc::new(|_| vec![RenderTemplate::View("core::blade.tracer.style".to_owned())]);

    let mut listeners: HashMap<String, Vec<RenderListener>> = HashMap::new();
    listeners
        .entry("bagisto.shop.layout.body.after".to_owned())
        .or_default()
        .push(tracer);
    listeners
        .entry("bagisto.shop.products.price.after".to_owned())
        .or_default()
        .push(Arc::new(booking_price_note));
    RwLock::new(listeners)
}

/// `Webkul\BookingProduct\Listeners\PriceNote::addNote`: a note below the price of a rental or
/// event, whose price is composed at add-to-cart time. Reads the `booking_products` the product
/// page loads into the product.
fn booking_price_note(params: &Value) -> Vec<RenderTemplate> {
    let product = &params["product"];

    if product["type"] != "booking" {
        return Vec::new();
    }

    let note_key = match product["booking_products"][0]["type"].as_str() {
        Some("rental") => "shop::app.products.view.type.booking.rental.rental-fee-note",
        Some("event") => "shop::app.products.view.type.booking.event.base-fee-note",
        _ => return Vec::new(),
    };

    vec![RenderTemplate::Html(format!(
        r#"<span class="mt-1 block text-xs font-normal text-zinc-500 max-sm:text-[11px]">{}</span>"#,
        crate::support::php::e(&crate::support::translator::trans(note_key, &[]))
    ))]
}

/// Adds a listener to the view render event `name` (`Event::listen('bagisto.…', ...)`).
///
/// The admin panel's screens are Inertia pages and render no view events: a listener of a
/// `bagisto.admin.*` event is kept but never called, and registering one logs a warning. Admin
/// screens take additions as sections ([`crate::admin_ui::sections`]).
pub fn listen_render(name: &str, listener: impl Fn(&Value) -> Vec<RenderTemplate> + Send + Sync + 'static) {
    if name.starts_with("bagisto.admin.") {
        tracing::warn!(
            event = name,
            "admin screens render no view events: register a section at one of \
             rusty_register::admin_ui::sections::MOUNT_POINTS instead"
        );
    }
    RENDER_LISTENERS
        .get_or_init(package_listeners)
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .entry(name.to_owned())
        .or_default()
        .push(Arc::new(listener));
}

/// The templates the listeners of `name` add for `params`.
pub fn render_templates(name: &str, params: &Value) -> Vec<RenderTemplate> {
    let listeners = RENDER_LISTENERS
        .get_or_init(package_listeners)
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(name)
        .cloned()
        .unwrap_or_default();

    listeners.iter().flat_map(|listener| listener(params)).collect()
}

/// The application's `Webkul\Theme\Themes` singleton: the themes it loaded and the one a request
/// applied last. It lives as long as the application, as the PHP singleton does, until
/// [`clear_resolved_instance`] forgets it.
#[derive(Debug, Default)]
pub struct Themes {
    state: RwLock<Option<ThemesState>>,
}

#[derive(Debug, Default, Clone)]
struct ThemesState {
    themes: Vec<Theme>,
    active: Option<Theme>,
}

/// `themes()`: runs `f` on the singleton, built (and its themes loaded) on first use.
fn with_themes<T>(f: impl FnOnce(&mut ThemesState) -> T) -> T {
    let config = laravel::config();
    let themes = config
        .get::<Themes>()
        .expect("the application registers the themes singleton");

    let mut state = themes.state.write().unwrap_or_else(std::sync::PoisonError::into_inner);

    let state = state.get_or_insert_with(|| {
        let mut state = ThemesState::default();
        load_into(&mut state);
        state
    });

    f(state)
}

/// `Themes::loadThemes`: appends the panel's themes from `config('themes.admin')` on an admin
/// request, else `config('themes.shop')`.
fn load_into(state: &mut ThemesState) {
    let panel = if core::try_current().is_some_and(|core| core.is_admin_request()) {
        "admin"
    } else {
        "shop"
    };

    let Some(Value::Object(themes)) = config::get(&format!("themes.{panel}")) else {
        return;
    };

    state
        .themes
        .extend(themes.iter().map(|(code, data)| theme_of(code, data)));
}

/// `themes()->loadThemes()`: reads the storefront and admin themes from the configuration again.
pub fn load_themes() {
    with_themes(load_into);
}

/// `themes()->set($themeName)`: applies the theme, a configured one or a bare one of that code.
pub fn set(code: &str) -> Theme {
    with_themes(|state| {
        let theme = state
            .themes
            .iter()
            .find(|theme| theme.code == code)
            .cloned()
            .unwrap_or_else(|| theme_of(code, &Value::Null));

        state.active = Some(theme.clone());

        theme
    })
}

/// `themes()->exists($themeName)`.
pub fn exists(code: &str) -> bool {
    with_themes(|state| state.themes.iter().any(|theme| theme.code == code))
}

/// `themes()->current()?->code`: the code of the theme the last request applied, if any.
pub fn current_code() -> Option<String> {
    with_themes(|state| state.active.as_ref().map(|theme| theme.code.clone()))
}

/// `Themes::clearResolvedInstance(Themes::class)`: forgets the applied theme, so the next request
/// applies one afresh.
pub fn clear_resolved_instance() {
    if let Some(themes) = laravel::config().get::<Themes>() {
        *themes.state.write().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// `Webkul\Shop\Http\Middleware\Theme::handle`: applies the current channel's theme when it is a
/// configured one, else `config('themes.shop-default')`.
pub fn apply_channel_theme() {
    let channel_theme = core::try_current()
        .and_then(|core| core.current_channel().and_then(|channel| channel.theme.clone()))
        .filter(|theme| !theme.is_empty());

    match channel_theme {
        Some(theme) if exists(&theme) => set(&theme),
        _ => set(config::get("themes.shop-default")
            .and_then(Value::as_str)
            .unwrap_or_default()),
    };
}

/// `new Theme($code, $data['name'] ?? '', ...)`.
fn theme_of(code: &str, data: &Value) -> Theme {
    let text = |key: &str| data.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();

    Theme {
        code: code.to_owned(),
        name: text("name"),
        assets_path: text("assets_path"),
        views_path: text("views_path"),
        views_namespace: data.get("views_namespace").and_then(Value::as_str).map(str::to_owned),
        vite: data.get("vite").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
    }
}

/// A theme of a panel, as `Webkul\Theme\Theme` holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub code: String,
    pub name: String,
    pub assets_path: String,
    pub views_path: String,
    /// The views namespace the theme registers its views under, if any.
    pub views_namespace: Option<String>,
    /// The theme's `vite` settings, as configured.
    pub vite: Value,
}

/// `themes()->getChannelThemes()`: every storefront theme `themes.shop` configures, in order, with
/// the name, paths, views namespace and Vite build each one registers.
pub fn channel_themes() -> Vec<Theme> {
    let Some(Value::Object(themes)) = config::get("themes.shop") else {
        return Vec::new();
    };

    let text = |data: &Value, key: &str| data.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();

    themes
        .iter()
        .map(|(code, data)| Theme {
            code: code.clone(),
            name: text(data, "name"),
            assets_path: text(data, "assets_path"),
            views_path: text(data, "views_path"),
            views_namespace: data.get("views_namespace").and_then(Value::as_str).map(str::to_owned),
            vite: data.get("vite").cloned().unwrap_or_else(|| Value::Array(Vec::new())),
        })
        .collect()
}
