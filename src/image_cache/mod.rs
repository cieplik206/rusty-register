//! Bagisto's `Webkul\ImageCache` package: the `cache/{template}/{filename}` route that serves stored
//! images cut through a template, the registry of templates the core and each storefront theme
//! define, and the urls the storefront builds for an image through them.
//!
//! PHP names a template by its class (`Webkul\ImageCache\Templates\Small`) in `config/imagecache.php`
//! and in a theme's `customize.image_cache.templates`, and builds it through the container. Here a
//! template is a type implementing [`Template`], registered under that class name with
//! [`register_template`], which stands in for the autoloader making the class exist.

pub mod controller;
pub mod exceptions;
pub mod image;
pub mod registry;
pub mod templates;

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, RwLock};

use laravel::storage;
use serde_json::{Map, Value};

pub use exceptions::{
    BindingResolution, ImageException, InvalidTemplate, UnprocessableImage, UnprocessableImageContext, UnreadableImage,
    UnreadableImageContext,
};
pub use image::{Image, to_webp};
pub use registry::{CheckedSets, PackageTemplateRegistry, TemplateRegistry, Templates, is_valid_template, registry};
pub use templates::{Large, Medium, Small};

use crate::support::core::config;

/// `ImageUrlBuilder::CORE_TEMPLATES`: the image sizes every image carries a url for, whether or
/// not a theme registers them.
pub const CORE_TEMPLATES: [&str; 3] = ["small", "medium", "large"];

/// `TemplateRegistry::RESERVED`: names the image cache controller answers itself in any letter
/// case, which no template may take.
pub const RESERVED: [&str; 3] = ["original", "download", "logo"];

/// `TemplateRegistry::THEME_SEPARATOR`: the mark joining a template name to the theme a url names
/// for it, as in `small@fashion`.
pub const THEME_SEPARATOR: &str = "@";

/// `TemplateRegistry::PINNED_THEME`: the request attribute that cuts its images for a theme its
/// host may not run, as the appearance preview does.
pub const PINNED_THEME: &str = "imagecache_pinned_theme";

/// `TemplateRegistry::PRODUCT_IMAGES`: the key under `customize.image_cache` listing the templates
/// product images carry.
pub const PRODUCT_IMAGES: &str = "product_images";

/// `TemplateRegistry::CATEGORY_IMAGES`: the key under `customize.image_cache` listing the templates
/// category logos and banners carry.
pub const CATEGORY_IMAGES: &str = "category_images";

/// `TemplateRegistry::SWATCH_IMAGES`: the key under `customize.image_cache` listing the templates
/// attribute option image swatches carry.
pub const SWATCH_IMAGES: &str = "swatch_images";

/// A boxed future the image cache's swappable services return.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// An image template filter: the `applyFilter()` method the image cache runs a stored image through.
pub trait Filter: Send + Sync {
    /// `applyFilter($image)`: the image cut by the template. A filter may fail, or abort with an
    /// HTTP error, before the image is processed.
    fn apply_filter(&self, image: Image) -> laravel::Result<Image>;
}

/// An image template class the image cache can build and apply.
pub trait Template: Filter + Sized + 'static {
    /// The PHP class name configuration names the template by.
    const CLASS: &'static str;

    /// `app($class)`: the filter built with what its constructor asks of the container.
    fn make() -> laravel::Result<Self>;
}

/// A template entry as configuration holds it: PHP config maps a name to a class name, or by
/// mistake to a closure, an object or a number, which the registry reports and skips.
#[derive(Clone)]
pub enum TemplateValue {
    /// A class name, as `Small::class`.
    Class(String),
    /// A closure taking the image.
    Closure(Arc<dyn Fn(Image) -> laravel::Result<Image> + Send + Sync>),
    /// An object rather than a class name.
    Object(Arc<dyn Filter>),
    /// Any other value, such as a number.
    Other(Value),
}

/// A value given to [`configure`]: plain configuration data, or a template entry no JSON value can
/// hold (a closure or an object).
#[derive(Clone)]
pub enum ConfigValue {
    Data(Value),
    Template(TemplateValue),
}

impl From<Value> for ConfigValue {
    fn from(value: Value) -> Self {
        Self::Data(value)
    }
}

impl From<TemplateValue> for ConfigValue {
    fn from(value: TemplateValue) -> Self {
        match value {
            TemplateValue::Class(class) => Self::Data(Value::String(class)),
            TemplateValue::Other(value) => Self::Data(value),
            template => Self::Template(template),
        }
    }
}

/// What the image cache keeps per application: the template entries no JSON value can hold, the
/// container bindings of template classes, the routes it booted and its report throttle.
/// Registered in the application's configuration, so each test's application keeps its own.
#[derive(Default)]
pub struct State {
    templates: RwLock<HashMap<String, TemplateValue>>,
    bindings: RwLock<HashMap<String, String>>,
    routes: RwLock<Vec<String>>,
    throttle: Mutex<HashMap<String, i64>>,
}

fn with_state<R>(read: impl FnOnce(&State) -> R) -> Option<R> {
    laravel::context::Context::current()?;

    let config = laravel::config();

    config.get::<State>().map(read)
}

/// `config([$key => $value])` for the configuration the image cache and the pages it serves read:
/// `imagecache.*` (its route, paths and core templates), `themes.*` (each storefront theme, its
/// `customize.image_cache` templates, image lists and placeholders, and its Vite settings),
/// `app.debug` and `responsecache.enabled`, for the rest of the test's application.
///
/// # Panics
///
/// Panics outside an application.
pub fn configure(key: &str, value: impl Into<ConfigValue>) {
    let template = match value.into() {
        ConfigValue::Data(value) => {
            config::set(key, value);
            None
        }
        ConfigValue::Template(template) => {
            config::set(key, Value::Null);
            Some(template)
        }
    };

    with_state(|state| {
        let mut templates = state.templates.write().unwrap_or_else(PoisonError::into_inner);
        let nested = format!("{key}.");

        templates.retain(|entry, _| entry != key && !entry.starts_with(&nested));

        if let Some(template) = template {
            templates.insert(key.to_owned(), template);
        }
    });
}

/// `config($key)` of the configuration [`configure`] writes, as the configuration files and
/// [`configure`] left it: `Value::Null` when unset, and for a template entry no JSON value can hold
/// (a closure or an object).
pub fn configured(key: &str) -> Value {
    config::get(key).cloned().unwrap_or(Value::Null)
}

/// The closure or object [`configure`] set a template entry to.
fn configured_template(key: &str) -> Option<TemplateValue> {
    with_state(|state| {
        state
            .templates
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    })
    .flatten()
}

type Constructor = fn() -> laravel::Result<Arc<dyn Filter>>;

fn construct<T: Template>() -> laravel::Result<Arc<dyn Filter>> {
    Ok(Arc::new(T::make()?))
}

/// The template classes that exist: the package's own and the storefront's cache filters, and
/// those [`register_template`] adds.
static CLASSES: LazyLock<RwLock<HashMap<&'static str, Constructor>>> = LazyLock::new(|| {
    use crate::shop::cache_filters;

    RwLock::new(HashMap::from([
        (Small::CLASS, construct::<Small> as Constructor),
        (Medium::CLASS, construct::<Medium>),
        (Large::CLASS, construct::<Large>),
        (cache_filters::Small::CLASS, construct::<cache_filters::Small>),
        (cache_filters::Medium::CLASS, construct::<cache_filters::Medium>),
        (cache_filters::Large::CLASS, construct::<cache_filters::Large>),
    ]))
});

/// `TemplateRegistry::DEFAULTS` and the autoloader: makes the template exist under its class name,
/// so configuration naming that class resolves to it.
pub fn register_template<T: Template>() {
    CLASSES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(T::CLASS, construct::<T>);
}

/// `class_exists($class) && method_exists($class, 'applyFilter')`, instantiable with a public
/// `applyFilter()`: whether a template class exists.
pub fn class_exists(class: &str) -> bool {
    CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .contains_key(class)
}

/// `app()->bind($abstract, $concrete)`: builds the template class `concrete` wherever the image
/// cache asks the container for `abstract`.
///
/// # Panics
///
/// Panics outside an application.
pub fn bind(abstract_class: &str, concrete_class: &str) {
    with_state(|state| {
        state
            .bindings
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(abstract_class.to_owned(), concrete_class.to_owned());
    })
    .expect("the application registers the image cache state");
}

/// `app($class)`: the filter of the template class, built through the container, failing with a
/// [`BindingResolution`] when its constructor asks for what the container cannot supply.
pub async fn make(class: &str) -> laravel::Result<Arc<dyn Filter>> {
    let concrete = concrete_class(class);
    let constructor = CLASSES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(concrete.as_str())
        .copied()
        .ok_or_else(|| BindingResolution(format!("Target class [{concrete}] does not exist.")))?;

    constructor()
}

pub(crate) fn concrete_class(class: &str) -> String {
    let mut concrete = class.to_owned();
    let mut resolved = HashSet::from([concrete.clone()]);

    while let Some(bound) = with_state(|state| {
        state
            .bindings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&concrete)
            .cloned()
    })
    .flatten()
    {
        if !resolved.insert(bound.clone()) {
            break;
        }
        concrete = bound;
    }

    concrete
}

/// Port of `ImageUrlBuilder::route`: the path the image cache route sits under, `imagecache.route`
/// trimmed of slashes, or `None` when it names none, which leaves the image cache off.
pub fn route() -> Option<String> {
    let route = config::get("imagecache.route")?.as_str()?;
    let route = route.trim_matches('/');

    (!route.is_empty()).then(|| route.to_owned())
}

/// Port of the `image_url` helper (`ImageUrlBuilder::url`): a stored image's url through one
/// template, naming any theme the request's images are pinned to, or `None` while the route is off.
pub async fn image_url(path: &str, template: &str) -> laravel::Result<Option<String>> {
    let registry = registry().await?;

    Ok(url_through(registry.as_ref(), path, template))
}

/// `ImageUrlBuilder::url`, for the views, which render synchronously.
pub fn url(path: &str, template: &str) -> Option<String> {
    url_through(&PackageTemplateRegistry::default(), path, template)
}

fn url_through(registry: &dyn TemplateRegistry, path: &str, template: &str) -> Option<String> {
    let route = route()?;

    let template = registry.qualify(template);

    Some(crate::support::core::site_url(&format!("{route}/{template}/{path}")))
}

/// Port of the `image_urls` helper (`ImageUrlBuilder::urls`): a stored image's urls through the
/// core sizes, the templates the current theme lists under `key` and the original, keyed as
/// `{name}_image_url` in that order, each linking the stored file while the route is off.
pub async fn image_urls(path: &str, key: Option<&str>) -> laravel::Result<Map<String, Value>> {
    crate::support::core::load().await?;

    let registry = registry().await?;

    let mut urls = Map::new();

    for template in template_names(registry.as_ref(), key) {
        let url = match url_through(registry.as_ref(), path, &template) {
            Some(url) => url,
            None => crate::support::storage::default_disk_url(path).await?,
        };

        urls.insert(format!("{template}_image_url"), Value::String(url));
    }

    Ok(urls)
}

/// `ImageUrlBuilder::urls` for code that cannot wait, through a registry of its own. While the
/// route is off, a disk's url is taken only when the disk builds it without waiting.
pub fn urls(path: &str, key: Option<&str>) -> laravel::Result<Map<String, Value>> {
    use futures_util::FutureExt;

    let registry = PackageTemplateRegistry::default();

    let mut urls = Map::new();

    for template in template_names(&registry, key) {
        let url = match url_through(&registry, path, &template) {
            Some(url) => url,
            None => crate::support::storage::default_disk_url(path)
                .now_or_never()
                .ok_or_else(|| laravel::Error::msg(format!("The url of [{path}] cannot be built at once.")))??,
        };

        urls.insert(format!("{template}_image_url"), Value::String(url));
    }

    Ok(urls)
}

/// `ImageUrlBuilder::templateNames($key)`: the core sizes, the templates the current theme lists
/// under the key and the original, each once.
fn template_names(registry: &dyn TemplateRegistry, key: Option<&str>) -> Vec<String> {
    let listed = match key.filter(|key| !key.is_empty()) {
        Some(key) => registry.listed(registry.current_theme().as_deref(), key),
        None => Vec::new(),
    };

    let mut names: Vec<String> = Vec::new();

    for name in CORE_TEMPLATES
        .iter()
        .map(|name| (*name).to_owned())
        .chain(listed)
        .chain(["original".to_owned()])
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }

    names
}

/// `request()->attributes->set(TemplateRegistry::PINNED_THEME, $theme)`: pins the current
/// request's images to a theme, or to none.
pub fn pin_theme(theme_code: Option<&str>) {
    laravel::context::add_hidden(PINNED_THEME, theme_code);
}

/// Port of `ImageCacheServiceProvider::register`: binds the request-scoped template registry,
/// unless one is bound already, and throttles the image cache's reports.
///
/// The container cannot take a binding once the application runs, so [`registry`] builds the
/// package's registry for each request whenever no other is bound, which is what `scopedIf`
/// leaves bound; and the image cache reports through [`report_throttled`], which is what the
/// handler's `throttleUsing` callbacks do. Nothing is left to register.
pub fn register() {}

/// Port of `ImageCacheServiceProvider::boot`: registers the `imagecache` route under
/// [`route`], or none while the image cache route is off.
pub fn boot() {
    let Some(route) = route() else {
        return;
    };

    with_state(|state| {
        let mut routes = state.routes.write().unwrap_or_else(PoisonError::into_inner);

        if !routes.contains(&route) {
            routes.push(route);
        }
    });
}

/// The paths [`boot`] registered the `imagecache` route under, in order.
pub fn routes() -> Vec<String> {
    with_state(|state| state.routes.read().unwrap_or_else(PoisonError::into_inner).clone()).unwrap_or_default()
}

/// A fault the image cache reports at most once an hour (`Limit::perHour(1)->by(...)`).
pub trait Throttled: std::error::Error + Send + Sync + Sized + 'static {
    /// What reports of the fault are throttled by.
    fn throttle_by(&self) -> String;
}

impl Throttled for InvalidTemplate {
    fn throttle_by(&self) -> String {
        self.message().to_owned()
    }
}

impl Throttled for UnprocessableImage {
    fn throttle_by(&self) -> String {
        self.throttle_key()
    }
}

impl Throttled for UnreadableImage {
    fn throttle_by(&self) -> String {
        self.throttle_key()
    }
}

/// `report($exception)` through the handler's `throttleUsing` callbacks of
/// `ImageCacheServiceProvider::throttleReports`: each fault is reported once an hour by its
/// throttle key, timed by the application's clock. The rate limiter's attempts are counted in the
/// application rather than in the cache, since a report is made from code that cannot wait.
pub fn report_throttled<E: Throttled>(exception: E) {
    let key = exception.throttle_by();

    let allowed = with_state(|state| {
        let now = laravel::now().timestamp().as_second();
        let mut throttle = state.throttle.lock().unwrap_or_else(PoisonError::into_inner);

        match throttle.get(&key) {
            Some(&available_at) if available_at > now => false,
            _ => {
                throttle.insert(key, now + 3600);
                true
            }
        }
    })
    .unwrap_or(true);

    if allowed {
        laravel::report(exception);
    }
}

/// A Flysystem operation failure (`League\Flysystem\FilesystemOperationFailed`) of the disk the
/// image cache reads.
#[derive(Debug, Clone, thiserror::Error)]
pub enum FilesystemOperationFailed {
    /// `UnableToReadFile`.
    #[error("Unable to read file from location: {location}. {reason}")]
    UnableToReadFile { location: String, reason: String },
    /// `UnableToCheckFileExistence`.
    #[error("Unable to check existence for: {location}")]
    UnableToCheckFileExistence { location: String, reason: String },
    /// `PathTraversalDetected`.
    #[error("Path traversal detected: {path}")]
    PathTraversalDetected { path: String },
}

impl FilesystemOperationFailed {
    /// `FilesystemOperationFailed::OPERATION_READ`.
    pub const OPERATION_READ: &'static str = "READ";

    /// `FilesystemOperationFailed::OPERATION_FILE_EXISTS`.
    pub const OPERATION_FILE_EXISTS: &'static str = "FILE_EXISTS";

    /// `$exception->operation()`. Flysystem's `PathTraversalDetected` is no operation failure and
    /// names none.
    pub fn operation(&self) -> &'static str {
        match self {
            Self::UnableToReadFile { .. } => Self::OPERATION_READ,
            Self::UnableToCheckFileExistence { .. } => Self::OPERATION_FILE_EXISTS,
            Self::PathTraversalDetected { .. } => "",
        }
    }
}

/// The default disk's driver as the image cache reads it (`Storage::getDriver()`), whatever the
/// disk's throw and report settings. The application binds the configured default disk; a test
/// swaps in another with `app.swap_as`, as PHP's `Storage::set` does.
pub trait ImageDisk: Send + Sync {
    /// `$driver->read($path)`.
    fn read<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Vec<u8>, FilesystemOperationFailed>>;

    /// `$driver->fileExists($path)`.
    fn file_exists<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<bool, FilesystemOperationFailed>>;
}

/// The configured default disk, read through Laravel's storage, which a test may fake.
pub struct DefaultDisk;

impl ImageDisk for DefaultDisk {
    fn read<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<Vec<u8>, FilesystemOperationFailed>> {
        Box::pin(async move {
            let failed = |error: laravel::Error| {
                if error.is::<storage::InvalidPath>() {
                    FilesystemOperationFailed::PathTraversalDetected { path: path.to_owned() }
                } else {
                    FilesystemOperationFailed::UnableToReadFile {
                        location: path.to_owned(),
                        reason: error.to_string(),
                    }
                }
            };

            let disk = storage::default_disk().map_err(failed)?;

            disk.get_with_limit(path, u64::MAX)
                .await
                .map(|contents| contents.to_vec())
                .map_err(failed)
        })
    }

    fn file_exists<'a>(&'a self, path: &'a str) -> BoxFuture<'a, Result<bool, FilesystemOperationFailed>> {
        Box::pin(async move {
            let failed = |error: laravel::Error| FilesystemOperationFailed::UnableToCheckFileExistence {
                location: path.to_owned(),
                reason: error.to_string(),
            };

            let disk = storage::default_disk().map_err(failed)?;

            disk.exists(path).await.map_err(failed)
        })
    }
}

/// Where the image cache controller fetches the Bagisto logo from (`fetchFromUrl`). The
/// application binds the HTTP fetch; a test swaps in another with `app.swap_as`, as PHP's partial
/// mock of the controller does.
pub trait RemoteImages: Send + Sync {
    /// `ImageCacheController::fetchFromUrl($url)`: the bytes at the url, failing when it cannot be
    /// fetched.
    fn fetch_from_url<'a>(&'a self, url: &'a str) -> BoxFuture<'a, laravel::Result<Vec<u8>>>;
}
