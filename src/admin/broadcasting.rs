//! Port of `packages/Webkul/Admin/src/Helpers/Broadcasting.php`: what the admin panel's
//! JavaScript client may know about the broadcast connection.

use std::collections::BTreeMap;

use laravel::config::broadcasting::{ConnectionConfig, Reverb};
use serde_json::{Value, json};

/// `Broadcasting::CLIENT_CONNECTIONS`: the broadcast connections a browser is able to open a
/// websocket against.
pub const CLIENT_CONNECTIONS: [&str; 2] = ["reverb", "pusher"];

/// `config('broadcasting')` as the helper reads it: the default connection and the settings of
/// each named connection.
#[derive(Clone, Debug, Default)]
pub struct BroadcastingConfig {
    /// `broadcasting.default`.
    pub default: Option<String>,
    /// `broadcasting.connections`, keyed by name.
    pub connections: BTreeMap<String, BroadcastConnection>,
}

/// `broadcasting.connections.{name}`.
#[derive(Clone, Debug, Default)]
pub struct BroadcastConnection {
    pub key: Option<String>,
    pub secret: Option<String>,
    pub app_id: Option<String>,
    pub options: BroadcastOptions,
}

/// `broadcasting.connections.{name}.options`.
#[derive(Clone, Debug, Default)]
pub struct BroadcastOptions {
    pub host: Option<String>,
    /// The port as configured, a number or numeric text.
    pub port: Option<Value>,
    pub scheme: Option<String>,
    pub cluster: Option<String>,
}

/// Port of `Webkul\Admin\Helpers\Broadcasting::clientConfig`: the public broadcasting settings for
/// the admin JavaScript client (`connection`, `key`, `host`, `port`, `forceTLS`, `cluster`), or
/// `None` when the default connection is not one a browser can reach or lacks a key or host.
pub fn client_config(config: &BroadcastingConfig) -> Option<Value> {
    let connection = config.default.as_deref()?;

    if !CLIENT_CONNECTIONS.contains(&connection) {
        return None;
    }

    let settings = config.connections.get(connection)?;
    let key = settings.key.as_deref().filter(|key| php_filled(key))?;
    let host = settings.options.host.as_deref().filter(|host| php_filled(host))?;

    Some(json!({
        "connection": connection,
        "key": key,
        "host": host,
        "port": settings.options.port.as_ref().map_or(443, php_int),
        "forceTLS": settings.options.scheme.as_deref().unwrap_or("https") == "https",
        "cluster": settings.options.cluster,
    }))
}

impl BroadcastingConfig {
    /// The application's `config('broadcasting')`. A Reverb connection's host, port and scheme
    /// come from its endpoint; the other connections the framework knows carry no settings a
    /// browser could use.
    pub fn from_app() -> Self {
        let broadcasting = &laravel::config().broadcasting;
        let connections = broadcasting
            .connections
            .iter()
            .map(|(name, connection)| {
                let settings = match connection {
                    ConnectionConfig::Reverb(reverb) => reverb_connection(reverb),
                    _ => BroadcastConnection::default(),
                };
                (name.clone(), settings)
            })
            .collect();

        Self {
            default: Some(broadcasting.default.clone()),
            connections,
        }
    }
}

fn reverb_connection(reverb: &Reverb) -> BroadcastConnection {
    let (scheme, authority) = reverb.endpoint.split_once("://").unwrap_or(("https", &reverb.endpoint));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        _ => (authority, None),
    };

    BroadcastConnection {
        key: Some(reverb.key.clone()),
        secret: Some(reverb.secret.clone()),
        app_id: Some(reverb.app_id.clone()),
        options: BroadcastOptions {
            host: Some(host.trim_start_matches('[').trim_end_matches(']').to_owned()),
            port: port.map(|port| Value::from(port.to_owned())),
            scheme: Some(scheme.to_owned()),
            cluster: None,
        },
    }
}

/// PHP's `! empty($value)` for a string.
fn php_filled(value: &str) -> bool {
    !value.is_empty() && value != "0"
}

/// PHP's `(int) $value` for a configured port.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .unwrap_or_else(|| number.as_f64().unwrap_or_default() as i64),
        Value::String(text) => {
            let digits: String = text
                .trim_start()
                .chars()
                .enumerate()
                .take_while(|(index, character)| character.is_ascii_digit() || (*index == 0 && *character == '-'))
                .map(|(_, character)| character)
                .collect();
            digits.parse().unwrap_or_default()
        }
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}
