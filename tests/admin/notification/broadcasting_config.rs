//! Port of `packages/Webkul/Admin/tests/Feature/Notification/BroadcastingConfigTest.php`.
//!
//! The Rust configuration cannot name the connections a browser cannot reach (`null`, `redis`,
//! `ably`) or Pusher, so the tests hand `config('broadcasting')` to the helper as a value: Bagisto's
//! `config/broadcasting.php` with no `REVERB_*`/`PUSHER_*`/`ABLY_*` variables set, plus each test's
//! `config([...])` overrides.

use std::collections::BTreeMap;

use app::admin::broadcasting::{BroadcastConnection, BroadcastOptions, BroadcastingConfig, client_config};
use serde_json::{Value, json};

/// Bagisto's `config/broadcasting.php` with the default connection given.
fn broadcasting(default: Option<&str>) -> BroadcastingConfig {
    let mut connections = BTreeMap::new();

    connections.insert(
        "reverb".to_owned(),
        BroadcastConnection {
            options: BroadcastOptions {
                port: Some(json!(443)),
                scheme: Some("https".into()),
                ..BroadcastOptions::default()
            },
            ..BroadcastConnection::default()
        },
    );
    connections.insert(
        "pusher".to_owned(),
        BroadcastConnection {
            options: BroadcastOptions {
                host: Some("api-mt1.pusher.com".into()),
                port: Some(json!(443)),
                scheme: Some("https".into()),
                ..BroadcastOptions::default()
            },
            ..BroadcastConnection::default()
        },
    );
    for name in ["ably", "log", "null"] {
        connections.insert(name.to_owned(), BroadcastConnection::default());
    }

    BroadcastingConfig {
        default: default.map(str::to_owned),
        connections,
    }
}

/// `config('broadcasting.connections.{name}')`, to override.
fn connection<'a>(config: &'a mut BroadcastingConfig, name: &str) -> &'a mut BroadcastConnection {
    config.connections.get_mut(name).expect("the connection is configured")
}

// Disabled Broadcasting

fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(connection: Option<&str>) {
    let config = broadcasting(connection);

    assert_eq!(client_config(&config), None);
}

#[allow(non_snake_case)]
#[test]
fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach__null() {
    should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(None);
}

#[allow(non_snake_case)]
#[test]
fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach__null_2() {
    should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(Some("null"));
}

#[allow(non_snake_case)]
#[test]
fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach__log() {
    should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(Some("log"));
}

#[allow(non_snake_case)]
#[test]
fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach__redis() {
    should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(Some("redis"));
}

#[allow(non_snake_case)]
#[test]
fn should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach__ably() {
    should_expose_no_client_configuration_for_a_connection_a_browser_cannot_reach(Some("ably"));
}

#[test]
fn should_expose_no_client_configuration_when_the_connection_has_no_key() {
    let mut config = broadcasting(Some("reverb"));
    let reverb = connection(&mut config, "reverb");
    reverb.key = None;
    reverb.options.host = Some("localhost".into());

    assert_eq!(client_config(&config), None);
}

#[test]
fn should_expose_no_client_configuration_when_the_connection_has_no_host() {
    let mut config = broadcasting(Some("reverb"));
    let reverb = connection(&mut config, "reverb");
    reverb.key = Some("reverb-key".into());
    reverb.options.host = None;

    assert_eq!(client_config(&config), None);
}

// Client Configuration

#[test]
fn should_expose_the_reverb_connection_to_the_browser() {
    let mut config = broadcasting(Some("reverb"));
    let reverb = connection(&mut config, "reverb");
    reverb.key = Some("reverb-key".into());
    reverb.options.host = Some("localhost".into());
    reverb.options.port = Some(json!("8080"));
    reverb.options.scheme = Some("http".into());

    assert_eq!(
        client_config(&config),
        Some(json!({
            "connection": "reverb",
            "key": "reverb-key",
            "host": "localhost",
            "port": 8080,
            "forceTLS": false,
            "cluster": null,
        }))
    );
}

#[test]
fn should_expose_the_pusher_connection_to_the_browser() {
    let mut config = broadcasting(Some("pusher"));
    let pusher = connection(&mut config, "pusher");
    pusher.key = Some("pusher-key".into());
    pusher.options.host = Some("api-mt1.pusher.com".into());
    pusher.options.port = Some(json!(443));
    pusher.options.scheme = Some("https".into());
    pusher.options.cluster = Some("mt1".into());

    assert_eq!(
        client_config(&config),
        Some(json!({
            "connection": "pusher",
            "key": "pusher-key",
            "host": "api-mt1.pusher.com",
            "port": 443,
            "forceTLS": true,
            "cluster": "mt1",
        }))
    );
}

// Secret Handling

#[test]
fn should_never_expose_the_application_secret_or_id_to_the_browser() {
    let mut config = broadcasting(Some("reverb"));
    let reverb = connection(&mut config, "reverb");
    reverb.key = Some("reverb-key".into());
    reverb.secret = Some("reverb-secret".into());
    reverb.app_id = Some("reverb-id".into());
    reverb.options.host = Some("localhost".into());

    // Pest's `toContain` needs an array to look in.
    let client = client_config(&config).expect("the reverb connection is exposed");
    let values: Vec<Value> = client
        .as_object()
        .map(|client| client.values().cloned().collect())
        .expect("the client configuration is an array");

    assert!(!values.contains(&json!("reverb-secret")));
    assert!(!values.contains(&json!("reverb-id")));
}
