//! Port of `Webkul\Product\Services\Search\SearchEngineManager` and
//! `Webkul\Product\Enums\SearchEngineEnum` / `SearchContextEnum`: which engine the catalog search
//! runs on in each context, the engines, and the image search uploads of
//! `Webkul\Product\Repositories\SearchRepository`.

pub mod connection;
pub mod engine;
pub mod indexer;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::db::{self, col};
use serde_json::Value;

pub use engine::{ElasticSearchEngine, SearchOptions, SearchResult};
pub use indexer::SearchIndexer;

use crate::attribute::attributes::find_by_code;
use crate::config::elasticsearch::Elasticsearch;
use crate::models::product::Product;
use crate::support::core::elastic_search::{Connection, ElasticSearch, ElasticsearchConfig, Pending, make_connection};
use crate::support::core::{self, config::is_truthy};

/// `SearchEngineManager::ENABLED_KEY`: the setting that turns the search engine integration on.
pub const ENABLED_KEY: &str = "search_engines.general.settings.enabled";

/// `SearchEngineManager::ENGINE_KEY`: the setting naming the search engine.
pub const ENGINE_KEY: &str = "search_engines.general.settings.engine";

/// `SearchEngineManager::ADMIN_MODE_KEY`: the search mode of the admin product grid.
pub const ADMIN_MODE_KEY: &str = "search_engines.general.products.admin_mode";

/// `SearchEngineManager::STOREFRONT_MODE_KEY`: the search mode of the storefront.
pub const STOREFRONT_MODE_KEY: &str = "search_engines.general.products.storefront_mode";

/// Port of `Webkul\Product\Enums\SearchEngineEnum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchEngine {
    Database,
    Elastic,
}

/// Port of `Webkul\Product\Enums\SearchContextEnum`: where a search is made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchContext {
    Storefront,
    Admin,
}

impl SearchEngine {
    /// `SearchEngineEnum::cases()`.
    pub const ALL: [SearchEngine; 2] = [SearchEngine::Database, SearchEngine::Elastic];

    /// The value the engine is stored as.
    pub fn value(self) -> &'static str {
        match self {
            SearchEngine::Database => "database",
            SearchEngine::Elastic => "elastic",
        }
    }

    /// `SearchEngineEnum::tryFrom($value)`.
    pub fn try_from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|engine| engine.value() == value)
    }

    /// `SearchEngineManager::toEngine($value, $fallback)`: a stored setting as an engine, the
    /// fallback when it is unset or unknown.
    fn from_setting(value: &Value, fallback: SearchEngine) -> SearchEngine {
        match value {
            Value::String(value) if !value.is_empty() => Self::try_from_value(value).unwrap_or(fallback),
            _ => fallback,
        }
    }

    /// Port of `SearchEngineManager::getMasterEngine`: the engine the settings name when the
    /// integration is on, else the database.
    pub async fn master() -> laravel::Result<Self> {
        let core = core::load().await?;

        if !is_truthy(&core.config_data(ENABLED_KEY)) {
            return Ok(SearchEngine::Database);
        }

        Ok(Self::from_setting(
            &core.config_data(ENGINE_KEY),
            SearchEngine::Database,
        ))
    }

    /// Port of `SearchEngineManager::isExternalEngineEnabled`.
    pub async fn is_external_engine_enabled() -> laravel::Result<bool> {
        Ok(Self::master().await? != SearchEngine::Database)
    }

    /// Port of `SearchEngineManager::resolveDriver`: the database unless the integration is on,
    /// else the engine the context's mode names, the master engine when it names none.
    pub async fn resolve(context: SearchContext) -> laravel::Result<Self> {
        let master = Self::master().await?;

        if master == SearchEngine::Database {
            return Ok(SearchEngine::Database);
        }

        let mode_key = match context {
            SearchContext::Admin => ADMIN_MODE_KEY,
            SearchContext::Storefront => STOREFRONT_MODE_KEY,
        };

        Ok(Self::from_setting(&core::load().await?.config_data(mode_key), master))
    }
}

/// Port of `SearchEngineManager::resolveDriver(SearchContextEnum::STOREFRONT)`.
pub async fn storefront_engine() -> laravel::Result<SearchEngine> {
    SearchEngine::resolve(SearchContext::Storefront).await
}

/// Port of `SearchEngineManager::resolveDriver(SearchContextEnum::ADMIN)`.
pub async fn admin_engine() -> laravel::Result<SearchEngine> {
    SearchEngine::resolve(SearchContext::Admin).await
}

/// `Webkul\Product\Repositories\SearchRepository::SEARCH_IMAGES_DIRECTORY`: where image search
/// uploads are kept, one folder per day.
pub const SEARCH_IMAGES_DIRECTORY: &str = "search-images";

/// Port of `ProductRepository::getSuggestions` in a search context: the database engine suggests
/// nothing.
pub async fn suggestions(context: SearchContext, query: Option<&str>) -> laravel::Result<Option<String>> {
    if query.is_none_or(|query| query.is_empty() || query == "0") {
        return Ok(None);
    }

    match SearchEngine::resolve(context).await? {
        SearchEngine::Database => Ok(None),
        SearchEngine::Elastic => ElasticSearchEngine.get_suggestions(query).await,
    }
}

/// Port of `SearchRepository::setSearchContext(SearchContextEnum::STOREFRONT)->getSuggestions($query)`.
pub async fn storefront_suggestions(query: Option<&str>) -> laravel::Result<Option<String>> {
    suggestions(SearchContext::Storefront, query).await
}

/// Port of `ElasticSearchEngine::formatIndexName`: the products index of a channel and locale,
/// lowercase as Elasticsearch requires, behind `config('elasticsearch.index_prefix')`.
pub async fn format_index_name(channel_code: &str, locale_code: &str) -> laravel::Result<String> {
    Ok(format_index_name_with(
        &connection::configured(&connection::Settings::new()).await?.index_prefix,
        channel_code,
        locale_code,
    ))
}

/// `ElasticSearchEngine::formatIndexName` with the index prefix already read.
pub fn format_index_name_with(prefix: &str, channel_code: &str, locale_code: &str) -> String {
    format!(
        "{prefix}products_{}_{}_index",
        channel_code.to_lowercase(),
        locale_code.to_lowercase()
    )
}

/// `config('elasticsearch')` as the environment sets it, before the recorded settings are laid
/// over it.
pub fn environment_config() -> ElasticsearchConfig {
    ElasticsearchConfig::from_env(laravel::config().section::<Elasticsearch>())
}

/// The client behind the `ElasticSearch` facade. PHP points the configuration at the recorded
/// settings once per request (`SearchEngineConfigurator::configure()` at boot) and builds the
/// client from it (`ElasticSearch::makeConnection`); here each request to Elasticsearch reads the
/// settings as they stand and builds its connection from them.
pub struct ElasticSearchClient {
    environment: ElasticsearchConfig,
}

impl ElasticSearchClient {
    /// `ElasticSearch::makeConnection()` for the configuration as it stands.
    async fn connection(&self) -> laravel::Result<Connection> {
        let config = connection::configure(self.environment.clone(), &connection::Settings::new()).await?;

        Ok(make_connection(&config)?)
    }
}

impl ElasticSearch for ElasticSearchClient {
    fn search(&self, params: Value) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.search(&params).await })
    }

    fn bulk(&self, params: Value) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.bulk(&params).await })
    }

    fn delete(&self, params: Value) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.delete(&params).await })
    }

    fn scroll(&self, params: Value) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.scroll(&params).await })
    }

    fn clear_scroll(&self, params: Value) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.clear_scroll(&params).await })
    }

    fn info(&self) -> Pending<'_> {
        Box::pin(async move { self.connection().await?.info().await })
    }
}

/// The client `ElasticSearch` sends requests with, from `config/elasticsearch.php`.
#[singleton(as = dyn ElasticSearch)]
async fn elastic_search_client(config: Section<Elasticsearch>) -> laravel::Result<ElasticSearchClient> {
    Ok(ElasticSearchClient {
        environment: ElasticsearchConfig::from_env(&config),
    })
}

/// Port of `ProductRepository::findBySlug` in the storefront search context: the id of the product
/// the engine finds by url key, else the one whose `url_key` value is the slug.
pub async fn find_product_by_slug(slug: &str) -> laravel::Result<Option<u32>> {
    if storefront_engine().await? == SearchEngine::Elastic
        && let Some(id) = ElasticSearchEngine.find_by_slug(slug).await?
    {
        return Ok(Product::find(id).await?.map(|product| product.id));
    }

    find_product_by_attribute_code("url_key", slug).await
}

/// Port of `ProductRepository::findByAttributeCode($code, $value)`: the product whose value of the
/// attribute is `value`, preferring the requested channel and locale.
pub async fn find_product_by_attribute_code(code: &str, value: &str) -> laravel::Result<Option<u32>> {
    let Some(attribute) = find_by_code(code).await? else {
        return Ok(None);
    };

    let values: Vec<(u32, Option<String>, Option<String>)> = db::table("product_attribute_values")
        .filter(col("attribute_id").eq(attribute.id))
        .filter(col(attribute.column_name()).eq(value))
        .select(["product_id", "channel", "locale"])
        .order_by("id")
        .get()
        .await?;

    let core = core::load().await?;
    let channel = core.requested_channel_code();
    let channel = channel.as_deref();
    let locale = core.requested_locale_code();
    let default_locale = core
        .default_channel()
        .and_then(|channel| core.channel_default_locale(channel))
        .map(|locale| locale.code.clone());

    let matching = |channel_code: Option<&str>, locale_code: Option<&str>| {
        values
            .iter()
            .find(|(_, channel, locale)| {
                channel_code.is_none_or(|code| channel.as_deref() == Some(code))
                    && locale_code.is_none_or(|code| locale.as_deref() == Some(code))
            })
            .map(|(product_id, _, _)| *product_id)
    };

    let in_locale = |channel_code: Option<&str>| {
        matching(channel_code, Some(&locale))
            .or_else(|| {
                default_locale
                    .as_deref()
                    .and_then(|code| matching(channel_code, Some(code)))
            })
            .or_else(|| matching(None, None))
    };

    Ok(match (attribute.value_per_channel, attribute.value_per_locale) {
        (true, true) => in_locale(channel),
        (true, false) => matching(channel, None),
        (false, true) => in_locale(None),
        (false, false) => matching(None, None),
    })
}
