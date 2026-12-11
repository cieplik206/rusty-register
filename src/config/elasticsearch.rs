use laravel::config::Section;

/// Bagisto's `config/elasticsearch.php`: the environment the Elasticsearch connections are built
/// from before the settings recorded in the admin panel are laid over them
/// (`Webkul\Product\Services\Search\Connections\ElasticConnection::configure`).
#[derive(Debug, Clone, Section)]
pub struct Elasticsearch {
    /// The host of the `default` and `api` connections; the `default` connection falls back to
    /// `http://localhost:9200`.
    #[env("ELASTICSEARCH_HOST")]
    pub host: Option<String>,

    /// The username of the `default` and `cloud` connections.
    #[env("ELASTICSEARCH_USER")]
    pub user: Option<String>,

    /// The password of the `default` and `cloud` connections.
    #[env("ELASTICSEARCH_PASS")]
    pub pass: Option<String>,

    /// The API key of the `api` and `cloud` connections.
    #[env("ELASTICSEARCH_API_KEY")]
    pub api_key: Option<String>,

    /// The Elastic Cloud ID of the `cloud` connection.
    #[env("ELASTICSEARCH_CLOUD_ID")]
    pub cloud_id: Option<String>,

    /// Prepended to every index name, so several stores may share one cluster.
    #[env("ELASTICSEARCH_INDEX_PREFIX", default = "")]
    pub index_prefix: String,
}
