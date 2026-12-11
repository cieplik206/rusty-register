//! Port of `Webkul\Product\Services\Search\Connections\ElasticConnection`,
//! `Webkul\Product\Enums\ElasticAuthEnum`, `SearchEngineStatusEnum`, `SearchEngineAvailability`,
//! `SearchEngineOptions` and the probe of `Webkul\Admin\Http\Controllers\SearchEngineController`:
//! how the cluster is reached with the settings the admin recorded, and whether it answers.

use std::collections::BTreeMap;

use laravel::cache;
use laravel::db::{self, col};
use laravel::time::ToSpan;
use serde_json::{Map, Value, json};

use super::{SearchEngine, environment_config};
use crate::support::core::elastic_search::{ElasticError, ElasticsearchConfig, make_connection};
use crate::support::translator::trans;

/// The recorded settings of an engine, or the values tried instead of them, by setting name
/// (`hosts`, `auth_type`, `api_key`, ...).
pub type Settings = BTreeMap<String, String>;

/// Port of `Webkul\Product\Enums\ElasticAuthEnum`: how the cluster is reached and authenticated
/// against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElasticAuth {
    /// Reached by host, with an open cluster that asks for nothing.
    None,
    /// Reached by host, with a username and password.
    Basic,
    /// Reached by host, with an API key.
    ApiKey,
    /// Reached by Cloud ID, with an API key.
    CloudApiKey,
    /// Reached by Cloud ID, with a username and password.
    CloudBasic,
}

impl ElasticAuth {
    /// `ElasticAuthEnum::cases()`.
    pub const ALL: [ElasticAuth; 5] = [
        ElasticAuth::None,
        ElasticAuth::Basic,
        ElasticAuth::ApiKey,
        ElasticAuth::CloudApiKey,
        ElasticAuth::CloudBasic,
    ];

    /// The value the way of connecting is stored as.
    pub fn value(self) -> &'static str {
        match self {
            ElasticAuth::None => "none",
            ElasticAuth::Basic => "basic",
            ElasticAuth::ApiKey => "api_key",
            ElasticAuth::CloudApiKey => "cloud_api_key",
            ElasticAuth::CloudBasic => "cloud_basic",
        }
    }

    /// `ElasticAuthEnum::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|auth| auth.value() == value)
    }

    /// `connection()`: the configured connection this way of connecting is carried by.
    pub fn connection(self) -> &'static str {
        match self {
            ElasticAuth::CloudApiKey | ElasticAuth::CloudBasic => "cloud",
            ElasticAuth::ApiKey => "api",
            ElasticAuth::None | ElasticAuth::Basic => "default",
        }
    }

    /// `settings()`: the settings this way of connecting reads, so the rest are left alone.
    pub fn settings(self) -> &'static [&'static str] {
        match self {
            ElasticAuth::None => &["hosts"],
            ElasticAuth::Basic => &["hosts", "username", "password"],
            ElasticAuth::ApiKey => &["hosts", "api_key"],
            ElasticAuth::CloudApiKey => &["cloud_id", "api_key"],
            ElasticAuth::CloudBasic => &["cloud_id", "username", "password"],
        }
    }

    /// `readers($setting)`: the ways of connecting that read a given setting.
    pub fn readers(setting: &str) -> Vec<&'static str> {
        Self::ALL
            .into_iter()
            .filter(|auth| auth.settings().contains(&setting))
            .map(ElasticAuth::value)
            .collect()
    }
}

/// `ElasticConnection::SETTINGS`: where each recorded setting belongs, per connection.
fn connection_settings(connection: &str) -> &'static [(&'static str, &'static str)] {
    match connection {
        "default" => &[("hosts", "hosts"), ("username", "user"), ("password", "pass")],
        "api" => &[("hosts", "hosts"), ("api_key", "key")],
        _ => &[
            ("cloud_id", "id"),
            ("api_key", "api_key"),
            ("username", "user"),
            ("password", "pass"),
        ],
    }
}

/// PHP's `empty()` of a setting.
fn is_empty(value: Option<&String>) -> bool {
    value.is_none_or(|value| value.is_empty() || value == "0")
}

/// Port of `ElasticConnection::settings`: the recorded settings for Elasticsearch, straight from
/// the table.
pub async fn recorded_settings() -> Settings {
    let prefix = format!("search_engines.{}.settings.", SearchEngine::Elastic.value());

    let rows: laravel::Result<Vec<(String, Option<String>)>> = db::table("core_config")
        .filter(col("code").like(format!("{prefix}%")))
        .order_by("id")
        .select(["code", "value"])
        .get()
        .await;

    rows.map(|rows| {
        rows.into_iter()
            .map(|(code, value)| (code.replace(&prefix, ""), value.unwrap_or_default()))
            .collect()
    })
    .unwrap_or_default()
}

/// Port of `ElasticConnection::auth`: how the settings say the cluster is reached; settings naming
/// none are read the old way, by whichever credential is filled in.
fn auth(settings: &Settings) -> ElasticAuth {
    if let Some(auth) = settings
        .get("auth_type")
        .and_then(|auth| ElasticAuth::try_from_value(auth))
    {
        return auth;
    }

    if !is_empty(settings.get("cloud_id")) {
        return if is_empty(settings.get("api_key")) {
            ElasticAuth::CloudBasic
        } else {
            ElasticAuth::CloudApiKey
        };
    }

    if !is_empty(settings.get("api_key")) {
        return ElasticAuth::ApiKey;
    }

    if is_empty(settings.get("username")) {
        ElasticAuth::None
    } else {
        ElasticAuth::Basic
    }
}

/// Port of `ElasticConnection::configure`: the configuration with the recorded settings, or the
/// values passed in, applied to it. Credentials the chosen authentication does not read are
/// cleared.
pub async fn configure(mut config: ElasticsearchConfig, overrides: &Settings) -> laravel::Result<ElasticsearchConfig> {
    let mut settings = recorded_settings().await;

    settings.extend(
        overrides
            .iter()
            .map(|(setting, value)| (setting.clone(), value.clone())),
    );

    if settings.is_empty() {
        return Ok(config);
    }

    if let Some(prefix) = settings.get("index_prefix").filter(|prefix| !is_empty(Some(prefix))) {
        config.index_prefix = prefix.clone();
    }

    let auth = auth(&settings);
    let name = auth.connection();

    config.connection = name.to_owned();

    let connection = config
        .connection_mut(name)
        .ok_or_else(|| laravel::Error::msg(format!("Elasticsearch connection [{name}] not configured.")))?;

    for (setting, key) in connection_settings(name) {
        if !auth.settings().contains(setting) {
            connection.set(key, None);

            continue;
        }

        let Some(value) = settings.get(*setting).filter(|value| !is_empty(Some(value))) else {
            continue;
        };

        connection.set(
            key,
            Some(if *setting == "hosts" {
                json!(value.split(',').map(str::trim).collect::<Vec<_>>())
            } else {
                json!(value)
            }),
        );
    }

    Ok(config)
}

/// `config('elasticsearch')` as it stands once the recorded settings, and the values passed in,
/// are applied to the environment's.
pub async fn configured(overrides: &Settings) -> laravel::Result<ElasticsearchConfig> {
    configure(environment_config(), overrides).await
}

/// Port of `Webkul\Product\Enums\SearchEngineStatusEnum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEngineStatus {
    /// The engine answered and is usable.
    Available,
    /// Nothing answered.
    Unreachable,
    /// Something answered but rejected the credentials.
    Unauthorized,
    /// Something answered but is not a server this engine supports.
    Incompatible,
    /// The connection itself has not been configured.
    Misconfigured,
}

impl SearchEngineStatus {
    pub const ALL: [SearchEngineStatus; 5] = [
        SearchEngineStatus::Available,
        SearchEngineStatus::Unreachable,
        SearchEngineStatus::Unauthorized,
        SearchEngineStatus::Incompatible,
        SearchEngineStatus::Misconfigured,
    ];

    pub fn value(self) -> &'static str {
        match self {
            SearchEngineStatus::Available => "available",
            SearchEngineStatus::Unreachable => "unreachable",
            SearchEngineStatus::Unauthorized => "unauthorized",
            SearchEngineStatus::Incompatible => "incompatible",
            SearchEngineStatus::Misconfigured => "misconfigured",
        }
    }

    /// `SearchEngineStatusEnum::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.value() == value)
    }

    /// `isUsable()`: whether this status means the engine may be used.
    pub fn is_usable(self) -> bool {
        self == SearchEngineStatus::Available
    }
}

/// `(string) $verdict['status']` as a status.
fn verdict_status(verdict: &Value) -> Option<SearchEngineStatus> {
    match verdict.get("status") {
        Some(Value::String(status)) => SearchEngineStatus::try_from_value(status),
        _ => None,
    }
}

/// Port of `ElasticConnection::probe`: asks the cluster who it is, through the settings passed in
/// rather than the recorded ones where given.
pub async fn probe_elastic(overrides: &Settings) -> laravel::Result<Value> {
    let config = configured(overrides).await?;

    let failed = |status: SearchEngineStatus| json!({ "status": status.value(), "host": config.host() });

    let info = match make_connection(&config) {
        Ok(connection) => connection.info().await,
        Err(error) => Err(error.into()),
    };

    let error = match info {
        Ok(info) => {
            return Ok(json!({
                "status": SearchEngineStatus::Available.value(),
                "host": config.host(),
                "cluster": info.get("cluster_name").cloned().unwrap_or(Value::Null),
                "version": info["version"].get("number").cloned().unwrap_or(Value::Null),
            }));
        }
        Err(error) => error,
    };

    let status = match error.downcast_ref::<ElasticError>() {
        Some(ElasticError::NoNodeAvailable(_) | ElasticError::ServerResponse { .. }) => SearchEngineStatus::Unreachable,
        Some(ElasticError::Authentication(_)) => SearchEngineStatus::Unauthorized,
        Some(ElasticError::ProductCheck) => SearchEngineStatus::Incompatible,
        Some(ElasticError::ClientResponse { status, .. }) => {
            if matches!(status, 401 | 403) {
                SearchEngineStatus::Unauthorized
            } else {
                SearchEngineStatus::Unreachable
            }
        }
        Some(ElasticError::InvalidArgument(_)) => SearchEngineStatus::Misconfigured,
        Some(ElasticError::CloudIdParse) | None => {
            laravel::report(error);

            SearchEngineStatus::Unreachable
        }
    };

    Ok(failed(status))
}

/// Port of `ElasticConnection::describesRecorded`: whether the given values describe the settings
/// as they are already recorded.
pub async fn describes_recorded(overrides: &Settings) -> bool {
    let settings = recorded_settings().await;

    overrides
        .iter()
        .all(|(setting, value)| settings.get(setting).map_or("", String::as_str) == value)
}

/// `SearchEngineAvailability::CACHE_TTL`: how long a recorded verdict is trusted for.
const CACHE_TTL_SECONDS: i64 = 300;

/// Port of `SearchEngineAvailability::isConnectable`: whether the engine answers to a connection at
/// all; the database needs nothing to reach.
pub fn is_connectable(engine: SearchEngine) -> bool {
    engine == SearchEngine::Elastic
}

/// Port of `SearchEngineAvailability::cacheKey`.
pub fn cache_key(engine: SearchEngine) -> String {
    format!("search_engines.{}.availability", engine.value())
}

/// Port of `SearchEngineAvailability::cached`: the engine's last recorded verdict, without
/// touching the network.
pub async fn cached(engine: SearchEngine) -> laravel::Result<Option<Value>> {
    cache::get::<Value>(&cache_key(engine)).await
}

/// Port of `SearchEngineAvailability::isAvailable`: whether the last recorded verdict says the
/// engine is usable.
pub async fn is_available(engine: SearchEngine) -> laravel::Result<bool> {
    Ok(cached(engine)
        .await?
        .as_ref()
        .and_then(verdict_status)
        .is_some_and(SearchEngineStatus::is_usable))
}

/// Port of `SearchEngineAvailability::record`.
async fn record(engine: SearchEngine, verdict: Value) -> laravel::Result<Value> {
    cache::put(&cache_key(engine), verdict.clone(), CACHE_TTL_SECONDS.seconds()).await?;

    Ok(verdict)
}

/// Port of `SearchEngineAvailability::probe`: asks the engine where it stands; the verdict is
/// recorded only when it describes the saved settings.
pub async fn probe(engine: SearchEngine, overrides: &Settings) -> laravel::Result<Value> {
    if !is_connectable(engine) {
        return record(engine, json!({ "status": SearchEngineStatus::Available.value() })).await;
    }

    let verdict = probe_elastic(overrides).await?;

    if describes_recorded(overrides).await {
        record(engine, verdict).await
    } else {
        Ok(verdict)
    }
}

/// `SearchEngineController::TESTABLE`: the settings a connection may be tried through.
const TESTABLE: [&str; 7] = [
    "auth_type",
    "hosts",
    "cloud_id",
    "username",
    "password",
    "api_key",
    "index_prefix",
];

/// `SearchEngineController::submitted`: the engine's settings as the form holds them; a field the
/// form leaves out keeps its saved value.
pub fn submitted(settings: &Value) -> Settings {
    let Value::Object(settings) = settings else {
        return Settings::new();
    };

    settings
        .iter()
        .filter(|(setting, _)| TESTABLE.contains(&setting.as_str()))
        .filter_map(|(setting, value)| {
            let value = match value {
                Value::String(value) => value.clone(),
                Value::Number(number) => number.to_string(),
                Value::Bool(true) => String::from("1"),
                Value::Bool(false) => String::new(),
                _ => return None,
            };

            Some((setting.clone(), value))
        })
        .collect()
}

/// Port of `SearchEngineController::testConnection`: asks a search engine whether it is reachable
/// through the settings on screen (`settings` of the request), answering the verdict with
/// `success` and `message`, `200` when usable and `422` otherwise. `None` is a 404: no such engine,
/// or one with no connection.
pub async fn test_connection(engine: &str, settings: &Value) -> laravel::Result<Option<(u16, Value)>> {
    let Some(engine) = SearchEngine::try_from_value(engine).filter(|engine| is_connectable(*engine)) else {
        return Ok(None);
    };

    let verdict = probe(engine, &submitted(settings)).await?;

    let status = verdict_status(&verdict).unwrap_or(SearchEngineStatus::Unreachable);

    let engine_name = trans(
        &format!(
            "admin::app.configuration.index.search-engines.engines.{}",
            engine.value()
        ),
        &[],
    );

    let mut response = match verdict {
        Value::Object(verdict) => verdict,
        _ => Map::new(),
    };

    response.insert(String::from("success"), json!(status.is_usable()));
    response.insert(
        String::from("message"),
        json!(trans(
            &format!(
                "admin::app.configuration.index.search-engines.test-connection.statuses.{}",
                status.value()
            ),
            &[("engine", &engine_name)],
        )),
    );

    Ok(Some((
        if status.is_usable() { 200 } else { 422 },
        Value::Object(response),
    )))
}

/// Port of `SearchEngineOptions::getEngineOptions`: the engines a store may choose as its default.
pub fn engine_options() -> Vec<Value> {
    SearchEngine::ALL
        .into_iter()
        .map(|engine| {
            json!({
                "title": format!("admin::app.configuration.index.search-engines.engines.{}", engine.value()),
                "value": engine.value(),
            })
        })
        .collect()
}

/// Port of `SearchEngineOptions::getContextOptions`: the engines a context may choose, after the
/// option to inherit the default (`SearchEngineOptions::INHERIT`).
pub fn context_options() -> Vec<Value> {
    let mut options = vec![json!({
        "title": "admin::app.configuration.index.search-engines.general.settings.inherit",
        "value": "",
    })];

    options.extend(engine_options());

    options
}

/// Port of `SearchEngineOptions::getElasticAuthOptions`: the ways an Elasticsearch cluster may be
/// reached and authenticated against.
pub fn elastic_auth_options() -> Vec<Value> {
    ElasticAuth::ALL
        .into_iter()
        .map(|auth| {
            json!({
                "title": format!(
                    "admin::app.configuration.index.search-engines.elastic.settings.auth-types.{}",
                    auth.value().replace('_', "-")
                ),
                "value": auth.value(),
            })
        })
        .collect()
}
