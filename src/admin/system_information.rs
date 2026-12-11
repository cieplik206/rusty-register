//! Port of `Webkul\Admin\Helpers\SystemInformation`: the facts the configuration's About page
//! reports on the store, its environment, services and storage.

use laravel::cache;
use laravel::db;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::product::search::{ENABLED_KEY, ENGINE_KEY, SearchEngine};
use crate::support::core::config::is_truthy;
use crate::support::core::filesystem::SupportedFilesystem;
use crate::support::translator::{self, trans};
use crate::support::{core, maintenance};

/// `SystemInformation::LANG`: where the page's wording is kept.
pub const LANG: &str = "admin::app.configuration.index.about.general.";

/// `SystemInformation::DYNAMIC_MAILER`: Bagisto's own mailer, which picks its transport when a
/// message is sent.
const DYNAMIC_MAILER: &str = "bagisto-dynamic-smtp";

/// `DynamicMailTransport::DRIVER_BREVO_API`.
const DRIVER_BREVO_API: &str = "brevo_api";

/// `SystemInformation::COLUMNS`: the column each section is read in, and its order within it.
const COLUMNS: [&[&str]; 2] = [
    &["bagisto", "database", "search", "mail", "storage", "cache"],
    &["environment", "drivers"],
];

/// `SystemInformation::SUPERSEDED`: reported entries another section carries.
const SUPERSEDED: [(&str, &[&str]); 1] = [("drivers", &["database", "mail"])];

/// `SystemInformation::RENAMED`: reported keys read under a clearer name.
const RENAMED: [(&str, &str, &str); 2] = [("drivers", "logs", "log"), ("drivers", "broadcasting", "broadcast")];

/// `SystemInformation::ICONS`.
const ICONS: [(&str, &str); 8] = [
    ("bagisto", "icon-store"),
    ("environment", "icon-settings"),
    ("database", "icon-list"),
    ("search", "icon-search"),
    ("drivers", "icon-configuration"),
    ("mail", "icon-mail"),
    ("storage", "icon-folder"),
    ("cache", "icon-repeat"),
];

/// `SearchEngineAvailability::CACHE_KEY`.
const SEARCH_AVAILABILITY_CACHE_KEY: &str = "search_engines.{engine}.availability";

/// One card of the page: a headed section and its rows, with how each row that describes a
/// service stands (`good` or `bad`), keyed by the row's label.
#[derive(Debug, Clone, Serialize)]
pub struct Card {
    pub icon: String,
    pub heading: String,
    pub entries: Map<String, Value>,
    pub health: Map<String, Value>,
}

/// A section's rows, in the order they are reported.
type Entries = Vec<(String, Value)>;

/// `app(SystemInformation::class)->columns()`: the sections dealt into the columns they are read
/// in.
pub async fn columns() -> laravel::Result<Vec<Vec<Card>>> {
    let mut sections = sections().await?;

    let mut columns: Vec<Vec<Card>> = vec![Vec::new(); COLUMNS.len()];

    for (index, keys) in COLUMNS.iter().enumerate() {
        for key in *keys {
            if let Some(position) = sections.iter().position(|(section, _)| section == key) {
                columns[index].push(sections.remove(position).1);
            }
        }
    }

    for (_, card) in sections {
        let shortest = columns
            .iter()
            .enumerate()
            .min_by_key(|(_, column)| column.len())
            .map_or(0, |(index, _)| index);

        columns[shortest].push(card);
    }

    Ok(columns)
}

/// `sections()`: every section, headed and ordered; a resolved section adds to the reported one
/// of the same name rather than replacing it.
async fn sections() -> laravel::Result<Vec<(String, Card)>> {
    let mut reported = reported();
    let mut health = Vec::new();

    for (section, entries) in resolved(&mut health).await? {
        match reported.iter_mut().find(|(key, _)| *key == section) {
            Some((_, existing)) => merge(existing, entries),
            None => reported.push((section, entries)),
        }
    }

    // `array_replace($ordered, $reported)`: the page's own order first, then any other section.
    let mut ordered: Vec<(String, Entries)> = Vec::new();

    for key in COLUMNS.iter().flat_map(|keys| keys.iter()) {
        if let Some(position) = reported.iter().position(|(section, _)| section == key) {
            ordered.push(reported.remove(position));
        }
    }

    ordered.extend(reported);

    let core = core::load().await?;
    let mut sections = Vec::new();

    for (key, entries) in ordered {
        let entries = rows(&core, &key, entries);

        if entries.is_empty() {
            continue;
        }

        let card = Card {
            icon: ICONS
                .iter()
                .find(|(section, _)| *section == key)
                .map_or("icon-information", |(_, icon)| icon)
                .to_owned(),
            heading: translate(&format!("sections.{}", key.replace('_', "-")), Some(&key)),
            entries,
            health: section_health(&health, &key),
        };

        sections.push((key, card));
    }

    Ok(sections)
}

/// `array_merge($reported[$section], $entries)`: a later value replaces an earlier one in place.
fn merge(existing: &mut Entries, entries: Entries) {
    for (key, value) in entries {
        match existing.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, slot)) => *slot = value,
            None => existing.push((key, value)),
        }
    }
}

/// `reported()`: what `php artisan about --json` says of the application.
///
/// The framework has no `about` command, so the facts it reports are read from the same
/// configuration here. PHP, Composer and Laravel versions have no counterpart, and neither have
/// the cached configuration, events, routes and views of the `cache` section.
fn reported() -> Vec<(String, Entries)> {
    let config = laravel::config();

    let environment = vec![
        ("application_name".to_owned(), Value::from(config.app.name.clone())),
        ("environment".to_owned(), Value::from(config.app.env.as_str())),
        ("debug_mode".to_owned(), Value::Bool(config.app.debug)),
        (
            "url".to_owned(),
            Value::from(config.app.url.replace("http://", "").replace("https://", "")),
        ),
        ("maintenance_mode".to_owned(), Value::Bool(maintenance::active())),
        (
            "timezone".to_owned(),
            Value::from(config.section::<crate::config::bagisto::Bagisto>().timezone.clone()),
        ),
        ("locale".to_owned(), Value::from(translator::default_locale())),
    ];

    let channels: Vec<Value> = config
        .logging
        .channels
        .iter()
        .map(|channel| Value::from(channel.destination.name()))
        .collect();

    // A stack of channels is reported by the channels it sends to.
    let logs = match channels.as_slice() {
        [channel] => channel.clone(),
        _ => Value::Array(channels),
    };

    // `array_filter`: a driver that is not set (Octane, Scout) is not reported.
    let drivers = vec![
        (
            "broadcasting".to_owned(),
            Value::from(config.broadcasting.default.clone()),
        ),
        ("cache".to_owned(), Value::from(config.cache.default.clone())),
        ("database".to_owned(), Value::from(config.database.default.clone())),
        ("logs".to_owned(), logs),
        ("mail".to_owned(), Value::from(config.mail.default.clone())),
        ("queue".to_owned(), Value::from(config.queue.default.clone())),
        (
            "session".to_owned(),
            Value::from(session_driver(&config.session.driver)),
        ),
    ];

    // `config('filesystems.links')`: `public_path('storage') => storage_path('app/public')`.
    let link = config.app.public_path("storage");
    let storage = vec![(link.to_string_lossy().into_owned(), Value::Bool(link.exists()))];

    vec![
        ("environment".to_owned(), environment),
        ("drivers".to_owned(), drivers),
        ("storage".to_owned(), storage),
    ]
}

/// The name Laravel gives a session driver.
fn session_driver(driver: &laravel::config::session::Driver) -> String {
    use laravel::config::session::Driver as Session;

    match driver {
        Session::File => "file".to_owned(),
        Session::Database => "database".to_owned(),
        Session::Redis => "redis".to_owned(),
        Session::Cookie => "cookie".to_owned(),
        Session::Memory => "array".to_owned(),
        Session::Custom(name) => name.clone(),
    }
}

/// `resolved()`: the facts the framework cannot report on Bagisto's behalf.
async fn resolved(health: &mut Vec<(String, &'static str)>) -> laravel::Result<Vec<(String, Entries)>> {
    let core = core::load().await?;

    Ok(vec![
        (
            "bagisto".to_owned(),
            vec![("version".to_owned(), Value::from(core::VERSION))],
        ),
        ("database".to_owned(), database().await),
        ("search".to_owned(), search(&core, health).await?),
        (
            "mail".to_owned(),
            vec![("transport".to_owned(), Value::from(mail_transport(&core)))],
        ),
        ("storage".to_owned(), storage(&core, health)),
    ])
}

/// `database()`: what the configured database reports about itself.
async fn database() -> Entries {
    match server_version().await {
        Ok((engine, version)) => vec![
            ("engine".to_owned(), Value::from(engine)),
            ("version".to_owned(), Value::from(version)),
        ],
        Err(_) => vec![
            (
                "engine".to_owned(),
                Value::from(laravel::config().database.default.clone()),
            ),
            (
                "version".to_owned(),
                Value::from(translate("values.not-available", None)),
            ),
        ],
    }
}

/// `getDriverTitle()` and `getServerVersion()` of the default connection.
async fn server_version() -> laravel::Result<(String, String)> {
    let connection = db::default_connection()?;

    let version = db::query!(connection, "SHOW server_version").scalar::<String>().await?;

    Ok((connection.driver().to_string(), version.unwrap_or_default()))
}

/// `search()`: the engine the catalog searches through, read from the last connection test; an
/// engine with no server behind it is reported by name alone.
async fn search(core: &core::Core, health: &mut Vec<(String, &'static str)>) -> laravel::Result<Entries> {
    let engine = master_engine(core);

    let name = Value::from(trans(
        &format!(
            "admin::app.configuration.index.search-engines.engines.{}",
            engine.value()
        ),
        &[],
    ));

    // `isConnectable()`: only Elasticsearch has a connection bound.
    if engine != SearchEngine::Elastic {
        return Ok(vec![("engine".to_owned(), name)]);
    }

    let probe = cache::get::<Value>(&SEARCH_AVAILABILITY_CACHE_KEY.replace("{engine}", engine.value()))
        .await?
        .filter(Value::is_object)
        .unwrap_or_else(|| Value::Object(Map::new()));

    let version = probe
        .get("version")
        .filter(|version| !version.is_null())
        .cloned()
        .unwrap_or_else(|| Value::from(translate("values.not-available", None)));

    Ok(vec![
        ("engine".to_owned(), name),
        ("version".to_owned(), version),
        ("status".to_owned(), Value::from(search_status(&probe, health))),
    ])
}

/// `SearchEngineManager::getMasterEngine()`.
fn master_engine(core: &core::Core) -> SearchEngine {
    if !is_truthy(&core.config_data(ENABLED_KEY)) {
        return SearchEngine::Database;
    }

    match core.config_data(ENGINE_KEY).as_str() {
        Some("elastic") => SearchEngine::Elastic,
        _ => SearchEngine::Database,
    }
}

/// `searchStatus($probe)`: how a recorded search verdict reads; a cluster never asked reads as
/// unknown rather than as failing.
fn search_status(probe: &Value, health: &mut Vec<(String, &'static str)>) -> String {
    const STATUSES: [&str; 5] = [
        "available",
        "unreachable",
        "unauthorized",
        "incompatible",
        "misconfigured",
    ];

    let status = match probe.get("status") {
        Some(Value::String(status)) => status.clone(),
        Some(Value::Number(status)) => status.to_string(),
        Some(Value::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    };

    let Some(status) = STATUSES.into_iter().find(|known| *known == status) else {
        return translate("values.not-checked", None);
    };

    health.push((
        "search.status".to_owned(),
        if status == "available" { "good" } else { "bad" },
    ));

    translate(&format!("statuses.{status}"), None)
}

/// `mailTransport()`: what mail leaves by; Bagisto's own mailer names no transport, so the choice
/// behind it is read instead.
fn mail_transport(core: &core::Core) -> String {
    let mailer = laravel::config().mail.default.clone();

    if mailer != DYNAMIC_MAILER {
        return mailer;
    }

    if core.config_data("emails.configure.smtp.driver").as_str() == Some(DRIVER_BREVO_API) {
        "Brevo API".to_owned()
    } else {
        "SMTP".to_owned()
    }
}

/// `storage()`: the storage uploads are saved to, named as the configuration screen names it;
/// local storage cannot fail, so only a remote disk is reported as standing or not.
fn storage(core: &core::Core, health: &mut Vec<(String, &'static str)>) -> Entries {
    let setting = core.config_data(SupportedFilesystem::CONFIG_KEY);
    let chosen = SupportedFilesystem::from_config(setting.as_str().unwrap_or_default());

    let title = match chosen {
        SupportedFilesystem::Local => "local",
        SupportedFilesystem::S3 => "s3",
        SupportedFilesystem::R2 => "r2",
    };

    let mut entries = vec![(
        "driver".to_owned(),
        Value::from(trans(
            &format!("admin::app.configuration.index.file-management.general.settings.drivers.{title}"),
            &[],
        )),
    )];

    // `adapter()`: the local disk needs none.
    if chosen == SupportedFilesystem::Local {
        return entries;
    }

    let in_effect = laravel::config().filesystems.default == chosen.value();

    health.push(("storage.status".to_owned(), if in_effect { "good" } else { "bad" }));

    entries.push((
        "status".to_owned(),
        Value::from(if in_effect {
            translate("statuses.available", None)
        } else {
            translate("values.not-available", None)
        }),
    ));

    entries
}

/// `entries($section, $entries)`: a section's rows, less those another section carries or that
/// report an unused feature.
fn rows(core: &core::Core, section: &str, entries: Entries) -> Map<String, Value> {
    let superseded = SUPERSEDED
        .iter()
        .find(|(owner, _)| *owner == section)
        .map_or(&[][..], |(_, keys)| *keys);

    let mut rows = Map::new();

    for (key, value) in entries {
        if superseded.contains(&key.as_str()) || idle(section, &key, &value) {
            continue;
        }

        rows.insert(label(section, &key), readable(core, section, &key, value));
    }

    rows
}

/// `idle()`: whether a row reports a default for something that is not running. Octane is never
/// reported here, as nothing is served through it.
fn idle(section: &str, key: &str, value: &Value) -> bool {
    if section != "drivers" {
        return false;
    }

    if key == "octane" {
        return true;
    }

    value.as_str() == Some("null")
}

/// `label()`: what a row is read by; a symbolic link is named after the directory it publishes,
/// not the absolute path it is reported under.
fn label(section: &str, key: &str) -> String {
    if key.contains(std::path::MAIN_SEPARATOR) {
        return translate("labels.link", None);
    }

    let renamed = RENAMED
        .iter()
        .find(|(owner, from, _)| *owner == section && *from == key)
        .map_or(key, |(_, _, to)| to);

    translate(&format!("labels.{}", renamed.replace('_', "-")), Some(key))
}

/// `readable()`: how a reported value reads, for the few that arrive as an identifier rather
/// than a name.
fn readable(core: &core::Core, section: &str, key: &str, value: Value) -> Value {
    if section == "drivers" {
        return driver(value);
    }

    if section != "environment" {
        return value;
    }

    match (key, value.as_str()) {
        ("environment", Some(environment)) => {
            Value::from(translate(&format!("environments.{environment}"), Some(environment)))
        }
        ("locale", Some(code)) => Value::from(
            core.all_locales()
                .into_iter()
                .find(|locale| locale.code == code)
                .map(|locale| locale.name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| code.to_owned()),
        ),
        _ => value,
    }
}

/// `driver()`: how a driver reads, so `sync` is shown by name rather than by its identifier, and
/// one this page has no name for reads as words.
fn driver(value: Value) -> Value {
    match value {
        Value::Array(entries) => Value::Array(entries.into_iter().map(driver).collect()),
        Value::String(name) => Value::from(translate(&format!("drivers.{name}"), Some(&name))),
        other => other,
    }
}

/// `health($section)`: a section's health, keyed by the label each fact is read under.
fn section_health(health: &[(String, &'static str)], section: &str) -> Map<String, Value> {
    health
        .iter()
        .filter_map(|(path, state)| {
            let (owner, key) = path.split_once('.').unwrap_or((path, ""));

            (owner == section).then(|| (label(section, key), Value::from(*state)))
        })
        .collect()
}

/// `translate()`: this page's wording, or the key read as words where it has none.
fn translate(key: &str, fallback: Option<&str>) -> String {
    let key_path = format!("{LANG}{key}");

    if translator::value_in(&key_path, &translator::locale()).is_some() {
        trans(&key_path, &[])
    } else {
        headline(fallback.unwrap_or(key))
    }
}

/// `Str::headline()`: words split on spaces, dashes, underscores and capitals, each title-cased.
fn headline(value: &str) -> String {
    let words: Vec<&str> = value.split_whitespace().collect();

    let parts: Vec<String> = if words.len() > 1 {
        words.into_iter().map(title).collect()
    } else {
        ucsplit(&words.join("_")).iter().map(|part| title(part)).collect()
    };

    parts
        .join("_")
        .replace(['-', ' '], "_")
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `Str::ucsplit()`: the string split before each capital letter.
fn ucsplit(value: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();

    for character in value.chars() {
        match parts.last_mut() {
            Some(part) if !character.is_uppercase() => part.push(character),
            _ => parts.push(character.to_string()),
        }
    }

    parts
}

/// `Str::title()`: `mb_convert_case($value, MB_CASE_TITLE)`.
fn title(value: &str) -> String {
    let mut titled = String::with_capacity(value.len());
    let mut at_word_start = true;

    for character in value.chars() {
        if at_word_start {
            titled.extend(character.to_uppercase());
        } else {
            titled.extend(character.to_lowercase());
        }

        at_word_start = !character.is_alphanumeric() && character != '\'';
    }

    titled
}
