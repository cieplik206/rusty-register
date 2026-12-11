//! Port of `Webkul\Core\ElasticSearch` and its facade `Webkul\Core\Facades\ElasticSearch`: the
//! Elasticsearch client the catalog search, the indexers and the admin product grid talk to, over
//! Elasticsearch's REST API through the framework's HTTP client.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use base64::Engine;
use laravel::http::Method;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use crate::config::elasticsearch::Elasticsearch;

/// A request to Elasticsearch in flight.
pub type Pending<'a> = Pin<Box<dyn Future<Output = laravel::Result<Value>> + Send + 'a>>;

/// The Elasticsearch client, resolved from the container as `Inject<dyn ElasticSearch>` so a test
/// may swap in its own with `app.swap_as`. Each method takes the parameters the PHP client takes
/// (`index`, `body`, `id`, ...) and returns Elasticsearch's answer.
pub trait ElasticSearch: Send + Sync {
    /// `ElasticSearch::search($params)`: runs a search request (`index`, `body`, ...) and returns
    /// Elasticsearch's response (`hits`, `aggregations`, ...).
    fn search(&self, params: Value) -> Pending<'_>;

    /// `ElasticSearch::bulk($params)`: runs the actions of `body`, one per line.
    fn bulk(&self, params: Value) -> Pending<'_> {
        unsupported("bulk", params)
    }

    /// `ElasticSearch::delete($params)`: removes the document `id` from `index`.
    fn delete(&self, params: Value) -> Pending<'_> {
        unsupported("delete", params)
    }

    /// `ElasticSearch::scroll($params)`: the next page of a scrolled search.
    fn scroll(&self, params: Value) -> Pending<'_> {
        unsupported("scroll", params)
    }

    /// `ElasticSearch::clearScroll($params)`: closes a scrolled search.
    fn clear_scroll(&self, params: Value) -> Pending<'_> {
        unsupported("clearScroll", params)
    }

    /// `ElasticSearch::info()`: who the cluster is.
    fn info(&self) -> Pending<'_> {
        unsupported("info", Value::Null)
    }
}

/// A client that cannot run the method, as a mock not told to expect it fails.
fn unsupported(method: &'static str, _params: Value) -> Pending<'static> {
    Box::pin(async move {
        Err(laravel::Error::msg(format!(
            "This Elasticsearch client does not support `{method}`."
        )))
    })
}

/// Why a request to Elasticsearch failed, as the PHP client's exceptions tell it apart.
#[derive(Debug)]
pub enum ElasticError {
    /// `Elastic\Elasticsearch\Exception\ClientResponseException`: Elasticsearch answered 4xx.
    ClientResponse { status: u16, body: String },
    /// `Elastic\Elasticsearch\Exception\ServerResponseException`: Elasticsearch answered 5xx.
    ServerResponse { status: u16, body: String },
    /// `Elastic\Transport\Exception\NoNodeAvailableException`: no host answered.
    NoNodeAvailable(String),
    /// `Elastic\Elasticsearch\Exception\ProductCheckException`: what answered is not
    /// Elasticsearch.
    ProductCheck,
    /// `Elastic\Elasticsearch\Exception\AuthenticationException`: the credentials cannot be used
    /// together.
    Authentication(String),
    /// `InvalidArgumentException`: the connection is not configured.
    InvalidArgument(String),
    /// `Elastic\Elasticsearch\Exception\CloudIdParseException`.
    CloudIdParse,
}

impl ElasticError {
    /// The HTTP status Elasticsearch answered with, when it answered.
    pub fn status(&self) -> Option<u16> {
        match self {
            ElasticError::ClientResponse { status, .. } | ElasticError::ServerResponse { status, .. } => Some(*status),
            _ => None,
        }
    }
}

impl fmt::Display for ElasticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElasticError::ClientResponse { status, body } | ElasticError::ServerResponse { status, body } => {
                write!(f, "{status} {body}")
            }
            ElasticError::NoNodeAvailable(reason) => write!(f, "No alive nodes. All the {reason}"),
            ElasticError::ProductCheck => write!(
                f,
                "The client noticed that the server is not Elasticsearch and we do not support this unknown product"
            ),
            ElasticError::Authentication(message) | ElasticError::InvalidArgument(message) => {
                write!(f, "{message}")
            }
            ElasticError::CloudIdParse => write!(f, "Cloud ID not valid"),
        }
    }
}

impl std::error::Error for ElasticError {}

/// Whether a failed request to Elasticsearch was answered with a 4xx status, as
/// `catch (ClientResponseException $e)` tells it.
pub fn is_client_response_error(error: &laravel::Error) -> bool {
    matches!(
        error.downcast_ref::<ElasticError>(),
        Some(ElasticError::ClientResponse { .. })
    )
}

/// One of `config('elasticsearch.connections')`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectionConfig {
    pub hosts: Option<Vec<String>>,
    pub user: Option<String>,
    pub pass: Option<String>,
    /// The `api` connection's API key.
    pub key: Option<String>,
    /// The `cloud` connection's Cloud ID.
    pub id: Option<String>,
    /// The `cloud` connection's API key.
    pub api_key: Option<String>,
}

impl ConnectionConfig {
    /// `config("elasticsearch.connections.{name}.{key}" => $value)`.
    pub fn set(&mut self, key: &str, value: Option<Value>) {
        let text = || {
            value.as_ref().and_then(|value| match value {
                Value::Null => None,
                Value::String(text) => Some(text.clone()),
                other => Some(other.to_string()),
            })
        };

        match key {
            "hosts" => {
                self.hosts = value.and_then(|value| match value {
                    Value::Array(hosts) => Some(
                        hosts
                            .iter()
                            .filter_map(|host| host.as_str().map(str::to_owned))
                            .collect(),
                    ),
                    Value::String(host) => Some(vec![host]),
                    _ => None,
                });
            }
            "user" => self.user = text(),
            "pass" => self.pass = text(),
            "key" => self.key = text(),
            "id" => self.id = text(),
            "api_key" => self.api_key = text(),
            _ => {}
        }
    }
}

/// `config('elasticsearch')`: the connection to build clients with, every connection's
/// parameters, and the index prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElasticsearchConfig {
    pub connection: String,
    pub default: ConnectionConfig,
    pub api: ConnectionConfig,
    pub cloud: ConnectionConfig,
    pub index_prefix: String,
}

impl ElasticsearchConfig {
    /// `config/elasticsearch.php` read from the environment.
    pub fn from_env(env: &Elasticsearch) -> Self {
        let filled = |value: &Option<String>| value.clone();

        Self {
            connection: String::from("default"),
            default: ConnectionConfig {
                hosts: Some(vec![
                    env.host
                        .clone()
                        .unwrap_or_else(|| String::from("http://localhost:9200")),
                ]),
                user: filled(&env.user),
                pass: filled(&env.pass),
                ..ConnectionConfig::default()
            },
            api: ConnectionConfig {
                hosts: Some(env.host.clone().into_iter().collect()),
                key: filled(&env.api_key),
                ..ConnectionConfig::default()
            },
            cloud: ConnectionConfig {
                id: filled(&env.cloud_id),
                api_key: filled(&env.api_key),
                user: filled(&env.user),
                pass: filled(&env.pass),
                ..ConnectionConfig::default()
            },
            index_prefix: env.index_prefix.clone(),
        }
    }

    /// `Arr::get(config('elasticsearch.connections'), $name)`.
    pub fn connection(&self, name: &str) -> Option<&ConnectionConfig> {
        match name {
            "default" => Some(&self.default),
            "api" => Some(&self.api),
            "cloud" => Some(&self.cloud),
            _ => None,
        }
    }

    /// The connection of that name, to configure.
    pub fn connection_mut(&mut self, name: &str) -> Option<&mut ConnectionConfig> {
        match name {
            "default" => Some(&mut self.default),
            "api" => Some(&mut self.api),
            "cloud" => Some(&mut self.cloud),
            _ => None,
        }
    }

    /// `ElasticConnection::host()`: the first host of the configured connection.
    pub fn host(&self) -> Option<String> {
        self.connection(&self.connection)
            .and_then(|connection| connection.hosts.as_ref())
            .and_then(|hosts| hosts.first().cloned())
    }
}

/// How requests to the cluster are authenticated.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Authentication {
    None,
    Basic { user: String, pass: String },
    ApiKey(String),
}

/// A client built from one connection: `ElasticSearch::makeConnection`.
#[derive(Clone, Debug)]
pub struct Connection {
    hosts: Vec<String>,
    authentication: Authentication,
}

/// Port of `ElasticSearch::makeConnection`: a client for the configured connection, by host or by
/// Cloud ID, with basic or API key authentication.
pub fn make_connection(config: &ElasticsearchConfig) -> Result<Connection, ElasticError> {
    let name = config.connection.as_str();

    let connection = config
        .connection(name)
        .ok_or_else(|| ElasticError::InvalidArgument(format!("Elasticsearch connection [{name}] not configured.")))?;

    let text = |value: &Option<String>| value.clone().unwrap_or_default();

    let (hosts, user, pass, api_key) = match name {
        "default" => (
            connection.hosts.clone().unwrap_or_default(),
            text(&connection.user),
            text(&connection.pass),
            String::new(),
        ),
        "api" => (
            connection.hosts.clone().unwrap_or_default(),
            String::new(),
            String::new(),
            text(&connection.key),
        ),
        _ => {
            let host = parse_elastic_cloud_id(&text(&connection.id))?;

            if connection.api_key.as_deref().is_some_and(|key| !key.is_empty()) {
                (vec![host], String::new(), String::new(), text(&connection.api_key))
            } else {
                (
                    vec![host],
                    text(&connection.user),
                    text(&connection.pass),
                    String::new(),
                )
            }
        }
    };

    // `ClientBuilder::build()`: basic authentication when both are given, an API key alone.
    let authentication = if !api_key.is_empty() {
        if !user.is_empty() {
            return Err(ElasticError::Authentication(String::from(
                "You cannot use APIKey and Basic Authenication together",
            )));
        }

        Authentication::ApiKey(api_key)
    } else if !user.is_empty() && !pass.is_empty() {
        Authentication::Basic { user, pass }
    } else {
        Authentication::None
    };

    let hosts: Vec<String> = hosts
        .into_iter()
        .map(|host| host.trim().to_owned())
        .filter(|host| !host.is_empty())
        .map(|host| {
            if host.contains("://") {
                host
            } else {
                format!("http://{host}")
            }
        })
        .collect();

    if hosts.is_empty() {
        return Err(ElasticError::InvalidArgument(format!(
            "Elasticsearch connection [{name}] has no host."
        )));
    }

    Ok(Connection { hosts, authentication })
}

/// `ClientBuilder::parseElasticCloudId`: the cluster's URL inside a Cloud ID
/// (`name:base64(host$es-uuid$kibana-uuid)`).
fn parse_elastic_cloud_id(cloud_id: &str) -> Result<String, ElasticError> {
    let (_, encoded) = cloud_id.split_once(':').ok_or(ElasticError::CloudIdParse)?;

    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()
        .and_then(|decoded| String::from_utf8(decoded).ok())
        .ok_or(ElasticError::CloudIdParse)?;

    let mut parts = decoded.split('$');
    let uri = parts.next().ok_or(ElasticError::CloudIdParse)?;
    let uuids = parts.next().ok_or(ElasticError::CloudIdParse)?;
    let es = uuids.split(':').next().unwrap_or(uuids);

    Ok(format!("https://{es}.{uri}"))
}

/// `$params['index']`: one index, or several joined by commas.
fn index_path(index: &Value) -> String {
    match index {
        Value::Array(indices) => indices
            .iter()
            .filter_map(|index| index.as_str().map(encode_segment))
            .collect::<Vec<_>>()
            .join(","),
        Value::String(index) => encode_segment(index),
        Value::Number(index) => index.to_string(),
        _ => String::new(),
    }
}

/// A path segment, percent-encoded as the PHP client's `encode()` does.
fn encode_segment(segment: &str) -> String {
    crate::support::php::rawurlencode(segment)
}

/// The query string parameters of a request, `true` and `false` as Elasticsearch reads them.
fn query_parameters(params: &Value, names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .filter_map(|name| {
            let value = params.get(*name)?;

            let text = match value {
                Value::Null => return None,
                Value::Bool(flag) => flag.to_string(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };

            Some(((*name).to_owned(), text))
        })
        .collect()
}

/// The body of a request to send.
enum Body {
    None,
    Json(Value),
    NdJson(String),
}

impl Connection {
    /// Sends one request, to each host in turn until one answers, as the transport's node pool
    /// retries; a 4xx or 5xx answer fails as the PHP client's response exceptions do.
    async fn send(
        &self,
        method: Method,
        path: &str,
        query: Vec<(String, String)>,
        body: Body,
        product_check: bool,
    ) -> laravel::Result<Value> {
        let mut last_failure = String::new();

        for host in &self.hosts {
            let url = format!("{}{path}", host.trim_end_matches('/'));

            let mut request: PendingRequest = match method {
                Method::GET => client::get(url),
                Method::PUT => client::put(url),
                Method::DELETE => client::delete(url),
                Method::HEAD => client::head(url),
                _ => client::post(url),
            };

            if !query.is_empty() {
                request = request.query(query.clone());
            }

            request = match &body {
                Body::None => request,
                Body::Json(body) => request.json(body.clone()),
                Body::NdJson(body) => request.body(body.clone(), "application/x-ndjson"),
            };

            request = match &self.authentication {
                Authentication::None => request,
                Authentication::Basic { user, pass } => request.basic_auth(user, pass),
                Authentication::ApiKey(key) => request.header("authorization", format!("ApiKey {key}")),
            };

            let response = match request.await {
                Ok(response) => response,
                Err(client::Error::Connection(error)) => {
                    last_failure = error.to_string();

                    continue;
                }
                Err(error) => return Err(error.into()),
            };

            let status = response.status().as_u16();

            if (400..500).contains(&status) {
                return Err(ElasticError::ClientResponse {
                    status,
                    body: response.text().into_owned(),
                }
                .into());
            }

            if status >= 500 {
                return Err(ElasticError::ServerResponse {
                    status,
                    body: response.text().into_owned(),
                }
                .into());
            }

            if product_check && response.header("x-elastic-product") != Some("Elasticsearch") {
                return Err(ElasticError::ProductCheck.into());
            }

            let text = response.text();

            if text.trim().is_empty() {
                return Ok(Value::Null);
            }

            return Ok(serde_json::from_str(&text)?);
        }

        Err(ElasticError::NoNodeAvailable(format!("{} nodes are down: {last_failure}", self.hosts.len())).into())
    }

    /// `Client::search`: `POST /{index}/_search`.
    pub async fn search(&self, params: &Value) -> laravel::Result<Value> {
        let index = index_path(&params["index"]);
        let path = if index.is_empty() {
            String::from("/_search")
        } else {
            format!("/{index}/_search")
        };

        let query = query_parameters(
            params,
            &["ignore_unavailable", "allow_no_indices", "scroll", "track_total_hits"],
        );

        let body = match &params["body"] {
            Value::Null => Body::None,
            body => Body::Json(body.clone()),
        };

        self.send(Method::POST, &path, query, body, false).await
    }

    /// `Client::bulk`: `POST /_bulk`, each action and document of `body` on its own line.
    pub async fn bulk(&self, params: &Value) -> laravel::Result<Value> {
        let lines: String = params["body"]
            .as_array()
            .map(|lines| lines.iter().map(|line| format!("{line}\n")).collect())
            .unwrap_or_default();

        let path = match index_path(&params["index"]) {
            index if index.is_empty() => String::from("/_bulk"),
            index => format!("/{index}/_bulk"),
        };

        let query = query_parameters(params, &["refresh"]);

        self.send(Method::POST, &path, query, Body::NdJson(lines), false).await
    }

    /// `Client::delete`: `DELETE /{index}/_doc/{id}`.
    pub async fn delete(&self, params: &Value) -> laravel::Result<Value> {
        let id = match &params["id"] {
            Value::String(id) => encode_segment(id),
            other => other.to_string(),
        };

        let path = format!("/{}/_doc/{id}", index_path(&params["index"]));
        let query = query_parameters(params, &["refresh"]);

        self.send(Method::DELETE, &path, query, Body::None, false).await
    }

    /// `Client::scroll`: `POST /_search/scroll`.
    pub async fn scroll(&self, params: &Value) -> laravel::Result<Value> {
        let body = json!({
            "scroll_id": params["scroll_id"],
            "scroll": params["scroll"],
        });

        self.send(Method::POST, "/_search/scroll", Vec::new(), Body::Json(body), false)
            .await
    }

    /// `Client::clearScroll`: `DELETE /_search/scroll`.
    pub async fn clear_scroll(&self, params: &Value) -> laravel::Result<Value> {
        let body = json!({ "scroll_id": params["scroll_id"] });

        self.send(Method::DELETE, "/_search/scroll", Vec::new(), Body::Json(body), false)
            .await
    }

    /// `Client::info`: `GET /`, checked to come from Elasticsearch.
    pub async fn info(&self) -> laravel::Result<Value> {
        self.send(Method::GET, "/", Vec::new(), Body::None, true).await
    }
}
