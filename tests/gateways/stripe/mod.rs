//! Port of `packages/Webkul/Stripe/tests`, with its `FakesStripeApi` concern and
//! `FakeStripeHttpClient` fixture.

mod stripe_checkout;
mod stripe_payment;
mod stripe_webhook;
mod unit;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use app::support::routes::urldecode;
use laravel::http::client::{self, HttpFake, Request};
use serde_json::{Map, Value, json};

use crate::support::set_config;

/// One request the application sent to the Stripe API.
#[derive(Clone, Debug)]
pub struct StripeRequest {
    pub method: String,
    pub path: String,
    /// The request's parameters, as the Stripe client encodes them: a form body, or the query of
    /// a `GET`. Every value arrives as a string.
    pub params: Value,
}

/// Port of `Webkul\Stripe\Tests\Fixtures\FakeStripeHttpClient`: answers each request to the Stripe
/// API from the responses keyed by method and path, such as `GET /v1/checkout/sessions`, or with
/// Stripe's not found error, and records it.
pub struct FakeStripeApi {
    _http: HttpFake,
    requests: Arc<Mutex<Vec<StripeRequest>>>,
}

impl FakeStripeApi {
    /// `requestsTo($method, $path)`: the requests sent to the given method and path.
    pub fn requests_to(&self, method: &str, path: &str) -> Vec<StripeRequest> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|request| request.method == method && request.path == path)
            .cloned()
            .collect()
    }
}

/// `fakeStripeApi($responses)`: answer every call to the Stripe API from the given
/// `(method and path, status, body)` responses for as long as the returned fake lives.
pub fn fake_stripe_api(responses: Vec<(&str, u16, Value)>) -> FakeStripeApi {
    let responses: HashMap<String, (u16, Value)> = responses
        .into_iter()
        .map(|(route, status, body)| (route.to_owned(), (status, body)))
        .collect();

    let requests = Arc::new(Mutex::new(Vec::new()));
    let recorded = Arc::clone(&requests);

    let http = client::fake().with("api.stripe.com/*", move |request: &Request| {
        let method = request.method().as_str().to_uppercase();
        let url = request.url();
        let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
        let path_and_query = without_scheme.find('/').map_or("/", |index| &without_scheme[index..]);
        let (path, query) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));

        let params = if query.is_empty() {
            parse_str(&String::from_utf8_lossy(request.body()))
        } else {
            parse_str(query)
        };

        recorded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(StripeRequest {
                method: method.clone(),
                path: path.to_owned(),
                params,
            });

        let (status, body) = responses.get(&format!("{method} {path}")).cloned().unwrap_or_else(|| {
            (
                404,
                json!({
                    "error": {
                        "type": "invalid_request_error",
                        "message": "No such resource.",
                    },
                }),
            )
        });

        client::response().status(status).json(body)
    });

    FakeStripeApi { _http: http, requests }
}

/// The settings every Stripe feature test starts from.
pub async fn configure_stripe() -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.active", json!("1")),
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("sk_test_fake_key")),
        (
            "sales.payment_methods.stripe.api_test_publishable_key",
            json!("pk_test_fake_key"),
        ),
    ])
    .await
}

/// PHP's `parse_str`: a query string into nested parameters, `a[b][0]=c` into
/// `{"a": {"b": ["c"]}}`, the lists Stripe's client numbers coming back as arrays.
pub fn parse_str(query: &str) -> Value {
    let mut params = Value::Object(Map::new());

    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = urldecode(key);
        let value = Value::String(urldecode(value));

        let (base, rest) = match key.find('[') {
            Some(index) => (&key[..index], &key[index..]),
            None => (key.as_str(), ""),
        };
        let mut path = vec![base.to_owned()];
        path.extend(
            rest.trim_start_matches('[')
                .trim_end_matches(']')
                .split("][")
                .filter(|segment| !rest.is_empty() && !segment.is_empty())
                .map(str::to_owned),
        );

        insert(&mut params, &path, value);
    }

    into_lists(params)
}

fn insert(target: &mut Value, path: &[String], value: Value) {
    let Value::Object(map) = target else {
        return;
    };

    match path {
        [] => {}
        [last] => {
            map.insert(last.clone(), value);
        }
        [first, rest @ ..] => {
            let entry = map.entry(first.clone()).or_insert_with(|| Value::Object(Map::new()));
            insert(entry, rest, value);
        }
    }
}

fn into_lists(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let is_list = !map.is_empty() && (0..map.len()).all(|index| map.contains_key(&index.to_string()));

            if is_list {
                let mut map = map;
                Value::Array(
                    (0..map.len())
                        .map(|index| into_lists(map.remove(&index.to_string()).unwrap_or(Value::Null)))
                        .collect(),
                )
            } else {
                Value::Object(map.into_iter().map(|(key, value)| (key, into_lists(value))).collect())
            }
        }
        other => other,
    }
}
