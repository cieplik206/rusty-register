//! Port of Bagisto's `core()` facade: the current channel, locale and currency of a request, and
//! the store's configuration values (`getConfigData`).
//!
//! Templates are rendered synchronously, so the channels, locales, currencies and `core_config`
//! rows a request needs are loaded once into a [`Core`] snapshot by the [`middleware`] (or by
//! [`load`] in jobs and commands) and read from the request's context afterwards.

pub mod cache_generation;
pub mod clean_content;
pub mod config;
pub mod currency_formatter;
pub mod depends_condition;
pub mod elastic_search;
pub mod emails;
pub mod exceptions;
pub mod exchange;
pub(crate) mod facade;
pub mod filesystem;
pub mod grammar;
pub mod maintenance;
pub mod media_file_name;
mod middleware;
pub mod pdf_handler;
pub mod postgres_sequences;
pub mod repositories;
pub mod rules;
pub mod sanitizer;
pub mod schedule;
pub mod sessions;
pub mod supported_currencies;
pub mod supported_locales;
pub mod svg_sanitizer;
pub mod system_config;

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};

use laravel::container::singleton;
use laravel::context::Context;
use laravel::db::{self, col};
use serde_json::{Map, Value};

use crate::models::core::{Channel, ChannelTranslation, CoreConfig, Currency, CurrencyExchangeRate, Locale};
use crate::models::user::Admin;
use crate::support::menu::Menu;
use crate::support::translator;
use crate::support::views::countries;

pub use middleware::core_context;

/// `core()->version()`.
pub const VERSION: &str = "2.5.1";

/// Everything `core()` reads from the database for one request.
#[derive(Debug)]
pub struct Store {
    pub channels: Vec<Channel>,
    pub channel_translations: Vec<ChannelTranslation>,
    pub locales: Vec<Locale>,
    pub currencies: Vec<Currency>,
    pub channel_locales: Vec<(u32, u32)>,
    pub channel_currencies: Vec<(u32, u32)>,
    pub config: Vec<CoreConfig>,
    pub exchange_rates: Vec<CurrencyExchangeRate>,
    /// The [`StoreGeneration`] the snapshot was read at.
    generation: u64,
}

impl Store {
    pub async fn load() -> laravel::Result<Self> {
        let generation = StoreGeneration::current().await?;

        Ok(Self {
            generation,
            channels: Channel::query().order_by(Channel::id).get().await?,
            channel_translations: ChannelTranslation::query()
                .order_by(ChannelTranslation::id)
                .get()
                .await?,
            locales: Locale::query().order_by(Locale::id).get().await?,
            currencies: Currency::query().order_by(Currency::id).get().await?,
            channel_locales: db::table("channel_locales")
                .select(["channel_id", "locale_id"])
                .order_by(col("locale_id"))
                .get::<(u32, u32)>()
                .await?,
            channel_currencies: db::table("channel_currencies")
                .select(["channel_id", "currency_id"])
                .order_by(col("currency_id"))
                .get::<(u32, u32)>()
                .await?,
            config: CoreConfig::query().order_by(CoreConfig::id).get().await?,
            exchange_rates: CurrencyExchangeRate::query()
                .order_by(CurrencyExchangeRate::id)
                .get()
                .await?,
        })
    }
}

/// How many times the application reloaded the store after writing to it. The repositories
/// `core()` reads through are cached under a generation token that every write moves on
/// (`CacheGeneration`), so a snapshot read before another request's write is stale.
#[derive(Debug, Default)]
pub struct StoreGeneration(AtomicU64);

#[singleton]
async fn store_generation() -> laravel::Result<StoreGeneration> {
    Ok(StoreGeneration::default())
}

impl StoreGeneration {
    async fn current() -> laravel::Result<u64> {
        Ok(laravel::resolve::<StoreGeneration>().await?.0.load(Ordering::SeqCst))
    }

    async fn bump() -> laravel::Result<()> {
        laravel::resolve::<StoreGeneration>()
            .await?
            .0
            .fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// What templates read of the request: Blade's `request()`, `url()` and route helpers.
#[derive(Debug, Clone, Default)]
pub struct RequestInfo {
    pub host: String,
    pub path: String,
    pub method: String,
    pub url: String,
    pub full_url: String,
    pub previous_url: Option<String>,
    pub route_name: Option<String>,
    pub route_params: Vec<(String, String)>,
    pub ip: String,
    /// The cookies templates read (`request()->cookie(..)`), decrypted.
    pub cookies: std::collections::BTreeMap<String, String>,
    /// The query string and body input, as `request()->input()` merges them.
    pub input: Map<String, Value>,
    pub query: Map<String, Value>,
    /// The directory below the document root the application is served from (Symfony's
    /// `getBaseUrl()`, read from `SCRIPT_NAME`), such as `/shop`; empty at the document root.
    pub base_url: String,
}

/// The `core()` state of one request (or job, or command).
#[derive(Debug)]
pub struct Core {
    store: Arc<Store>,
    request: RequestInfo,
    admin: RwLock<Option<Arc<Admin>>>,
    /// Input added with `request()->merge()` after the request was captured.
    merged_input: RwLock<Map<String, Value>>,
    current_channel: RwLock<Option<u32>>,
    /// `core()->setCurrentChannel($previewed)`: a copy of a channel carrying what the appearance
    /// preview shows it with, which stands in for the current channel from then on.
    previewed_channel: OnceLock<Channel>,
    default_channel: RwLock<Option<u32>>,
    current_currency: RwLock<Option<String>>,
    /// What views read through `core()` beyond the store, which their handlers load before
    /// rendering since views render synchronously: see [`Core::load_countries`].
    view_data: RwLock<Map<String, Value>>,
    /// The `Webkul\Core\Menu` singleton, whose items each view of the request reads and changes.
    menu: Arc<Mutex<Menu>>,
}

#[derive(Default)]
struct Slot {
    core: RwLock<Option<Arc<Core>>>,
    /// The request [`use_request`] made current before anything loaded `core()`.
    pending_request: RwLock<Option<RequestInfo>>,
}

/// The current request's `core()`, or `None` before [`load`] or the middleware ran.
pub fn try_current() -> Option<Arc<Core>> {
    slot()?.core.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The current request's `core()`.
///
/// # Panics
///
/// Panics outside a request that ran [`core_context`] and outside [`load`].
pub fn current() -> Arc<Core> {
    try_current().expect("core() is only available after the core_context middleware or core::load()")
}

/// The current `core()`, loading it for the application URL's host when nothing loaded it yet.
pub async fn load() -> laravel::Result<Arc<Core>> {
    if let Some(core) = try_current() {
        if core.store.generation < StoreGeneration::current().await? {
            return reload(&core).await;
        }

        return Ok(core);
    }

    let pending = slot().and_then(|slot| {
        slot.pending_request
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    });
    if let Some(request) = pending {
        return boot(request).await;
    }

    let url = laravel::config().app.url.trim_end_matches('/').to_owned();
    boot(RequestInfo {
        host: host_of(&url),
        path: String::from("/"),
        method: String::from("GET"),
        full_url: url.clone(),
        url,
        ..RequestInfo::default()
    })
    .await
}

/// Reloads the snapshot, keeping the request's host, input and current channel and currency.
/// Call it after writing channels, locales, currencies or configuration within a request.
pub async fn refresh() -> laravel::Result<Arc<Core>> {
    let previous = load().await?;

    StoreGeneration::bump().await?;

    reload(&previous).await
}

/// A fresh snapshot of the store for the request `previous` served, keeping its state.
async fn reload(previous: &Core) -> laravel::Result<Arc<Core>> {
    let core = Arc::new(Core {
        store: Arc::new(Store::load().await?),
        request: previous.request.clone(),
        admin: RwLock::new(previous.admin()),
        menu: Arc::default(),
        merged_input: RwLock::new(
            previous
                .merged_input
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ),
        current_channel: RwLock::new(*previous.current_channel.read().unwrap_or_else(PoisonError::into_inner)),
        previewed_channel: previous.previewed_channel.clone(),
        default_channel: RwLock::new(*previous.default_channel.read().unwrap_or_else(PoisonError::into_inner)),
        current_currency: RwLock::new(
            previous
                .current_currency
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ),
        view_data: RwLock::new(
            previous
                .view_data
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ),
    });
    install(Arc::clone(&core));
    Ok(core)
}

/// Boot `core()` for the given request, as the `core_context` middleware does.
pub async fn boot(request: RequestInfo) -> laravel::Result<Arc<Core>> {
    let core = Arc::new(Core {
        store: Arc::new(Store::load().await?),
        request,
        admin: RwLock::new(None),
        menu: Arc::default(),
        merged_input: RwLock::new(Map::new()),
        current_channel: RwLock::new(None),
        previewed_channel: OnceLock::new(),
        default_channel: RwLock::new(None),
        current_currency: RwLock::new(None),
        view_data: RwLock::new(Map::new()),
    });
    install(Arc::clone(&core));
    Ok(core)
}

fn install(core: Arc<Core>) {
    if let Some(slot) = slot() {
        *slot.core.write().unwrap_or_else(PoisonError::into_inner) = Some(core);
    }
}

/// The context's slot for its `core()`. Templates read it synchronously, and the memoized
/// computation has nothing to wait for, so its first poll is always ready...
fn slot() -> Option<Arc<Slot>> {
    Context::current()?;

    let mut slot = std::pin::pin!(laravel::context::once(|| async { Arc::new(Slot::default()) }));
    match slot
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(slot) => Some(slot),
        std::task::Poll::Pending => None,
    }
}

/// `is_admin_request($request)`: whether the request's path, percent-decoded and without its
/// query, starts with the admin URL as its leading segment.
pub fn is_admin_request(request: &laravel::http::Request) -> bool {
    is_admin_path(request.path())
}

/// `$request->is($adminUrl, $adminUrl.'/*')` for the configured admin URL, over the decoded path.
fn is_admin_path(path: &str) -> bool {
    let admin_url = config::admin_url();
    let admin_url = admin_url.trim_matches('/');

    if admin_url.is_empty() {
        return false;
    }

    let path = crate::support::php::rawurldecode(path.trim_matches('/'));
    let path = if path.is_empty() { "/" } else { path.as_str() };

    path == admin_url || path.starts_with(&format!("{admin_url}/"))
}

/// A scalar input value as PHP reads it as a string.
fn scalar_input(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(true) => Some("1".to_owned()),
        _ => None,
    }
}

/// `url($path)`: the path under the root the request was served from, which keeps the directory
/// below the document root the application runs in; a URL is returned as it is.
pub fn site_url(path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") || path.starts_with("//") {
        return path.to_owned();
    }

    let served_from = try_current().and_then(|core| {
        let base = core.request.base_url.trim_end_matches('/');
        (!base.is_empty()).then(|| {
            let scheme = core.request.url.split_once("://").map_or("http", |(scheme, _)| scheme);
            format!("{scheme}://{}{base}", host_of(&core.request.url))
        })
    });

    match served_from {
        Some(root) => format!("{root}/{}", path.trim_matches('/')),
        None => laravel::url::to(path),
    }
}

fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or_default().to_owned()
}

/// Port of the `clean_content($content)` helper: template and PHP syntax is stripped from rich
/// text, and any brace pair left is escaped, so the content cannot run as a template.
///
/// The helper runs `Purify::clean` (HTMLPurifier with `config/purify.php`) first; no HTML purifier
/// is ported yet, so the markup itself is kept as given.
pub fn clean_content(content: &str) -> String {
    static PATTERNS: std::sync::LazyLock<[regex::Regex; 4]> = std::sync::LazyLock::new(|| {
        [
            r"\{\{.*?\}\}",
            r"\{!!.*?!!\}",
            r"@(php|if|else|endif|foreach|endforeach|for|endfor|while|endwhile|switch|endswitch|case|break|continue|include|extends|section|endsection|yield|push|endpush|stack|endstack)",
            r"(?s)<\?php.*?\?>",
        ]
        .map(|pattern| regex::Regex::new(pattern).unwrap_or_else(|error| panic!("{error}")))
    });

    let mut cleaned = content.to_owned();

    for pattern in PATTERNS.iter() {
        cleaned = pattern.replace_all(&cleaned, "").into_owned();
    }

    cleaned
        .replace("{{", "&#123;&#123;")
        .replace("}}", "&#125;&#125;")
        .replace("{!!", "&#123;!!")
        .replace("!!}", "!!&#125;")
}

impl Core {
    /// Loads `core()->countries()` (`DB::table('countries')->get()`) and
    /// `core()->groupedStatesByCountries()` (the `country_states` rows grouped by country code)
    /// and `core()->countryName()` for the views a handler is about to render.
    pub async fn load_countries(&self) -> laravel::Result<()> {
        let countries: Vec<Value> = db::table("countries")
            .get::<crate::data_grid::GridRow>()
            .await?
            .into_iter()
            .map(|row| Value::Object(row.0))
            .collect();

        let mut grouped = Map::new();
        for row in db::table("country_states").get::<crate::data_grid::GridRow>().await? {
            let state = row.0;
            let code = config::display(state.get("country_code").unwrap_or(&Value::Null));

            if let Value::Array(states) = grouped.entry(code).or_insert_with(|| Value::Array(Vec::new())) {
                states.push(Value::Object(state));
            }
        }

        let names = countries::country_names().await?;

        let mut view_data = self.view_data.write().unwrap_or_else(PoisonError::into_inner);
        view_data.insert("countries".to_owned(), Value::Array(countries));
        view_data.insert("groupedStatesByCountries".to_owned(), Value::Object(grouped));
        view_data.insert(countries::COUNTRY_NAMES.to_owned(), names);

        Ok(())
    }

    /// Hands views data a handler or middleware loaded for them, under `key`.
    pub fn set_view_data(&self, key: &str, value: Value) {
        self.view_data
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), value);
    }

    /// What [`Core::load_countries`] and its kin loaded for views, by the `core()` method name.
    pub fn view_data(&self, method: &str) -> Option<Value> {
        self.view_data
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(method)
            .cloned()
    }

    /// `app(Menu::class)`: the menu every view of this request shares.
    pub fn menu(&self) -> Arc<Mutex<Menu>> {
        Arc::clone(&self.menu)
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn request(&self) -> &RequestInfo {
        &self.request
    }

    /// A request input value (`request()->input($key)`), as the middleware captured it and
    /// `request()->merge()` added to it.
    pub fn input(&self, key: &str) -> Option<String> {
        let merged = self.merged_input.read().unwrap_or_else(PoisonError::into_inner);

        merged
            .get(key)
            .or_else(|| self.request.input.get(key))
            .and_then(scalar_input)
            .filter(|value| !value.is_empty())
    }

    /// A query string value (`request()->query($key)`); input merged into a `GET` request is
    /// part of its query, as Laravel merges into the request's input source.
    pub fn query(&self, key: &str) -> Option<String> {
        let merged = self.merged_input.read().unwrap_or_else(PoisonError::into_inner);
        let is_get = matches!(self.request.method.as_str(), "GET" | "HEAD" | "");

        is_get
            .then(|| merged.get(key))
            .flatten()
            .or_else(|| self.request.query.get(key))
            .and_then(scalar_input)
            .filter(|value| !value.is_empty())
    }

    /// `request()->merge($input)`: add input to the request `core()` reads.
    pub fn merge_input(&self, input: Map<String, Value>) {
        self.merged_input
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(input);
    }

    /// The admin signed in through the `admin` guard.
    pub fn admin(&self) -> Option<Arc<Admin>> {
        self.admin.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn set_admin(&self, admin: Option<Admin>) {
        *self.admin.write().unwrap_or_else(PoisonError::into_inner) = admin.map(Arc::new);
    }

    /// `is_admin_request()`: whether the path is the admin URL or below it.
    pub fn is_admin_request(&self) -> bool {
        is_admin_path(&self.request.path)
    }

    pub fn all_channels(&self) -> &[Channel] {
        &self.store.channels
    }

    pub fn channel_by_code(&self, code: &str) -> Option<&Channel> {
        self.store.channels.iter().find(|channel| channel.code == code)
    }

    pub fn channel_by_id(&self, id: u32) -> Option<&Channel> {
        self.store.channels.iter().find(|channel| channel.id == id)
    }

    /// `getCurrentChannel()`: the channel whose hostname matches the request, else the first
    /// channel.
    pub fn current_channel(&self) -> Option<&Channel> {
        self.current_channel_for_host(&self.request.host)
    }

    /// `getCurrentChannel($hostname)`: the channel serving the host, else the first channel.
    pub fn current_channel_for_host(&self, hostname: &str) -> Option<&Channel> {
        if let Some(channel) = self.previewed_channel.get() {
            return Some(channel);
        }

        if let Some(id) = *self.current_channel.read().unwrap_or_else(PoisonError::into_inner) {
            return self.channel_by_id(id);
        }

        let candidates = [
            hostname.to_owned(),
            format!("http://{hostname}"),
            format!("https://{hostname}"),
        ];
        let channel = self
            .store
            .channels
            .iter()
            .find(|channel| {
                channel
                    .hostname
                    .as_ref()
                    .is_some_and(|hostname| candidates.contains(hostname))
            })
            .or_else(|| self.store.channels.first())?;

        *self.current_channel.write().unwrap_or_else(PoisonError::into_inner) = Some(channel.id);
        Some(channel)
    }

    /// `setCurrentChannel($channel)` with a channel the store does not hold as it is, such as the
    /// appearance preview's copy carrying the previewed theme. Set once per request.
    pub fn set_current_channel_to(&self, channel: Channel) {
        *self.current_channel.write().unwrap_or_else(PoisonError::into_inner) = Some(channel.id);
        let _ = self.previewed_channel.set(channel);
    }

    pub fn set_current_channel(&self, channel_id: u32) {
        *self.current_channel.write().unwrap_or_else(PoisonError::into_inner) = Some(channel_id);
    }

    pub fn current_channel_code(&self) -> Option<&str> {
        self.current_channel().map(|channel| channel.code.as_str())
    }

    /// `getDefaultChannel()`: the channel set as the default one, else the one named by
    /// `config('app.channel')`, else the first channel.
    pub fn default_channel(&self) -> Option<&Channel> {
        if let Some(id) = *self.default_channel.read().unwrap_or_else(PoisonError::into_inner) {
            return self.channel_by_id(id);
        }

        self.channel_by_code(&config::app_channel())
            .or_else(|| self.store.channels.first())
    }

    /// `setDefaultChannel($channel)`.
    pub fn set_default_channel(&self, channel_id: u32) {
        *self.default_channel.write().unwrap_or_else(PoisonError::into_inner) = Some(channel_id);
    }

    pub fn default_channel_code(&self) -> Option<&str> {
        self.default_channel().map(|channel| channel.code.as_str())
    }

    /// `getRequestedChannel()`: the channel named by the `channel` query parameter, else the
    /// current channel.
    pub fn requested_channel(&self) -> Option<&Channel> {
        self.query("channel")
            .and_then(|code| self.channel_by_code(&code))
            .or_else(|| self.current_channel())
    }

    /// `getRequestedChannelCode()`: `request()->input('channel')`, else the current, else the
    /// default channel's code.
    pub fn requested_channel_code(&self) -> Option<String> {
        self.requested_channel_code_with(true)
    }

    /// `getRequestedChannelCode($fallback)`: the requested channel's code, falling back to the
    /// current channel's only when `fallback` is set.
    pub fn requested_channel_code_with(&self, fallback: bool) -> Option<String> {
        let code = self.input("channel");

        if !fallback {
            return code;
        }

        code.or_else(|| self.current_channel_code().map(str::to_owned))
            .or_else(|| self.default_channel_code().map(str::to_owned))
    }

    pub fn channel_name(&self, channel: &Channel) -> String {
        let translated = |locale: &str| {
            self.store
                .channel_translations
                .iter()
                .find(|translation| translation.channel_id == channel.id && translation.locale == locale)
                .map(|translation| translation.name.clone())
        };

        translated(&translator::locale())
            .or_else(|| translated(&translator::fallback_locale()))
            .unwrap_or_default()
    }

    pub fn channel_translation(&self, channel: &Channel, locale: &str) -> Option<&ChannelTranslation> {
        self.store
            .channel_translations
            .iter()
            .find(|translation| translation.channel_id == channel.id && translation.locale == locale)
    }

    pub fn channel_locales(&self, channel: &Channel) -> Vec<&Locale> {
        self.store
            .channel_locales
            .iter()
            .filter(|(channel_id, _)| *channel_id == channel.id)
            .filter_map(|(_, locale_id)| self.locale_by_id(*locale_id))
            .collect()
    }

    pub fn channel_currencies(&self, channel: &Channel) -> Vec<&Currency> {
        self.store
            .channel_currencies
            .iter()
            .filter(|(channel_id, _)| *channel_id == channel.id)
            .filter_map(|(_, currency_id)| self.currency_by_id(*currency_id))
            .collect()
    }

    pub fn channel_default_locale(&self, channel: &Channel) -> Option<&Locale> {
        self.locale_by_id(channel.default_locale_id)
    }

    pub fn channel_base_currency(&self, channel: &Channel) -> Option<&Currency> {
        self.currency_by_id(channel.base_currency_id)
    }

    /// `Channel::resolveLocaleCode`: the code when the channel has the locale, else its default.
    pub fn resolve_locale_code(&self, channel: &Channel, code: &str) -> String {
        if self.channel_locales(channel).iter().any(|locale| locale.code == code) {
            return code.to_owned();
        }

        self.channel_default_locale(channel)
            .map(|locale| locale.code.clone())
            .unwrap_or_default()
    }

    /// All locales sorted by name, like `core()->getAllLocales()`.
    pub fn all_locales(&self) -> Vec<&Locale> {
        let mut locales: Vec<&Locale> = self.store.locales.iter().collect();
        locales.sort_by(|a, b| a.name.cmp(&b.name));
        locales
    }

    pub fn locale_by_code(&self, code: &str) -> Option<&Locale> {
        self.store.locales.iter().find(|locale| locale.code == code)
    }

    pub fn locale_by_id(&self, id: u32) -> Option<&Locale> {
        self.store.locales.iter().find(|locale| locale.id == id)
    }

    /// The locale of `app()->getLocale()`, else of the fallback locale.
    pub fn current_locale(&self) -> Option<&Locale> {
        self.locale_by_code(&translator::locale())
            .or_else(|| self.locale_by_code(&translator::fallback_locale()))
    }

    /// `request()->input('locale')`, else the application locale.
    pub fn requested_locale_code(&self) -> String {
        self.requested_locale_code_for("locale")
    }

    pub fn requested_locale_code_for(&self, key: &str) -> String {
        self.input(key).unwrap_or_else(translator::locale)
    }

    /// `getRequestedLocaleCode($localeKey, $fallback)`.
    pub fn requested_locale_code_with(&self, key: &str, fallback: bool) -> Option<String> {
        if !fallback {
            return self.input(key);
        }

        Some(self.requested_locale_code_for(key))
    }

    /// `getRequestedLocale()`: the locale named by the `locale` query parameter, else the
    /// current locale.
    pub fn requested_locale(&self) -> Option<&Locale> {
        match self.query("locale") {
            Some(code) => self.locale_by_code(&code),
            None => self.current_locale(),
        }
    }

    /// `getRequestedLocaleCodes()`: the requested locale code, every locale's code when the locale
    /// switcher asks for `all`.
    pub fn requested_locale_codes(&self) -> Vec<String> {
        match self.input("locale") {
            Some(code) if code == "all" => self.all_locales().iter().map(|locale| locale.code.clone()).collect(),
            Some(code) => vec![code],
            None => vec![translator::locale()],
        }
    }

    pub fn requested_locale_code_in_requested_channel(&self) -> String {
        let code = self.requested_locale_code();
        match self.requested_channel() {
            Some(channel) => self.resolve_locale_code(channel, &code),
            None => code,
        }
    }

    pub fn all_currencies(&self) -> &[Currency] {
        &self.store.currencies
    }

    pub fn currency_by_code(&self, code: &str) -> Option<&Currency> {
        self.store.currencies.iter().find(|currency| currency.code == code)
    }

    pub fn currency_by_id(&self, id: u32) -> Option<&Currency> {
        self.store.currencies.iter().find(|currency| currency.id == id)
    }

    /// The currency named by `config('app.currency')`, else the first currency.
    pub fn base_currency(&self) -> Option<&Currency> {
        self.currency_by_code(&config::app_currency())
            .or_else(|| self.store.currencies.first())
    }

    pub fn channel_base_currency_of_current(&self) -> Option<&Currency> {
        self.current_channel()
            .and_then(|channel| self.channel_base_currency(channel))
    }

    /// `setCurrentCurrency($code)`: the named currency, else the channel's base currency.
    pub fn set_current_currency(&self, code: &str) {
        let currency = self
            .currency_by_code(code)
            .or_else(|| self.channel_base_currency_of_current())
            .map(|currency| currency.code.clone());

        *self.current_currency.write().unwrap_or_else(PoisonError::into_inner) = currency;
    }

    pub fn current_currency(&self) -> Option<&Currency> {
        let code = self
            .current_currency
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match code {
            Some(code) => self.currency_by_code(&code),
            None => self.channel_base_currency_of_current(),
        }
    }

    /// `core()->getConfigData($field)` for the requested channel and locale.
    pub fn config_data(&self, field: &str) -> Value {
        self.config_data_in(field, None, None)
    }

    /// `core()->getConfigData($field, $channel, $locale)`.
    pub fn config_data_in(&self, field: &str, channel: Option<&str>, locale: Option<&str>) -> Value {
        let channel = channel
            .filter(|code| !code.is_empty())
            .map(str::to_owned)
            .or_else(|| self.requested_channel_code());
        let locale = locale
            .filter(|code| !code.is_empty())
            .map_or_else(|| self.requested_locale_code(), str::to_owned);

        match self.config_row(field, channel.as_deref(), &locale) {
            Some(row) => Value::String(row.value.clone()),
            None => config::default_value(field),
        }
    }

    /// The configuration value as text, the way Blade prints it (`null` and `false` are empty).
    pub fn config_str(&self, field: &str) -> String {
        config::display(&self.config_data(field))
    }

    /// Whether the configuration value is truthy by PHP's rules.
    pub fn config_flag(&self, field: &str) -> bool {
        config::is_truthy(&self.config_data(field))
    }

    fn config_row(&self, field: &str, channel: Option<&str>, locale: &str) -> Option<&CoreConfig> {
        let definition = config::field(field);
        let channel_based = definition.is_some_and(|field| config::is_truthy(&field["channel_based"]));
        let locale_based = definition.is_some_and(|field| config::is_truthy(&field["locale_based"]));

        self.store.config.iter().find(|row| {
            row.code == field
                && (!channel_based || row.channel_code.as_deref() == channel)
                && (!locale_based || row.locale_code.as_deref() == Some(locale))
        })
    }
}

/// `app()->instance('request', Request::create($url))`: the code that runs next sees a `GET` of
/// `url` as the current request, such as an admin page.
///
/// `Request::create` routes nothing, so the request has no route name, no cookies, no body and is
/// served from the document root. A URL without a scheme and host is taken on the application
/// URL's host. The current channel and currency `core()` resolved stay, as the `core()` singleton
/// keeps them in PHP; input merged into the previous request goes with it. When nothing loaded
/// `core()` yet, the next [`load`] boots it for this request.
///
/// # Panics
///
/// Panics outside an application.
pub fn use_request(url: &str) {
    let request = request_for(url);

    let Some(slot) = slot() else {
        panic!("core::use_request() runs inside an application");
    };

    let Some(previous) = try_current() else {
        *slot.pending_request.write().unwrap_or_else(PoisonError::into_inner) = Some(request);
        return;
    };

    install(Arc::new(Core {
        store: Arc::clone(&previous.store),
        request,
        admin: RwLock::new(previous.admin()),
        menu: Arc::default(),
        merged_input: RwLock::new(Map::new()),
        current_channel: RwLock::new(*previous.current_channel.read().unwrap_or_else(PoisonError::into_inner)),
        default_channel: RwLock::new(*previous.default_channel.read().unwrap_or_else(PoisonError::into_inner)),
        current_currency: RwLock::new(
            previous
                .current_currency
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ),
        view_data: RwLock::new(
            previous
                .view_data
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        ),
        previewed_channel: OnceLock::new(),
    }));
}

/// `Request::create($url)`: a `GET` of the URL, its query string parsed into the input.
fn request_for(url: &str) -> RequestInfo {
    let absolute = if url.contains("://") {
        url.to_owned()
    } else {
        let app_url = laravel::config().app.url.clone();
        let origin = app_url
            .split_once("://")
            .map(|(scheme, rest)| format!("{scheme}://{}", rest.split('/').next().unwrap_or_default()))
            .unwrap_or_else(|| String::from("http://localhost"));

        format!("{origin}/{}", url.trim_start_matches('/'))
    };

    let (address, query) = absolute
        .split_once('?')
        .map_or((absolute.as_str(), ""), |(address, query)| (address, query));
    let (scheme, rest) = address.split_once("://").unwrap_or(("http", address));
    let host = rest.split('/').next().unwrap_or_default().to_owned();
    let path = format!("/{}", rest[host.len()..].trim_matches('/'));

    // Symfony's `getUri()`: the path normalized, the query string sorted.
    let url = format!("{scheme}://{host}{}", if path == "/" { "" } else { path.as_str() });
    let mut pairs: Vec<&str> = query.split('&').filter(|pair| !pair.is_empty()).collect();
    pairs.sort_unstable();
    let full_url = if pairs.is_empty() {
        url.clone()
    } else {
        format!("{url}?{}", pairs.join("&"))
    };

    let query = crate::support::routes::parse_query(query);

    RequestInfo {
        host,
        path,
        method: String::from("GET"),
        url,
        full_url,
        input: query.clone(),
        query,
        ..RequestInfo::default()
    }
}
