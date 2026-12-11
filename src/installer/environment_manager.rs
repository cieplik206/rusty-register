//! Port of `Webkul\Installer\Helpers\EnvironmentManager`.
//!
//! The Rust application connects to its database through `DATABASE_URL` (with `DB_CONNECTION`
//! naming the connection) rather than through Laravel's `DB_HOST`, `DB_PORT`, ... keys. Writing the
//! database details therefore also writes the `DATABASE_URL` they make, and loading them reads it
//! back; the `DB_*` keys are still written where the `.env` has them, as Bagisto writes them.

use std::path::PathBuf;

use laravel::config::database::ConnectionConfig;
use serde_json::{Map, Value};

use crate::support::php;

/// The `.env` keys the commands the installer runs must read from the file it just wrote,
/// rather than inherit from the process that started them: what `loadEnvConfigs()` puts into the
/// configuration before Bagisto calls them in the same process.
pub const LOADED_KEYS: [&str; 8] = [
    "APP_ENV",
    "APP_NAME",
    "APP_URL",
    "APP_TIMEZONE",
    "APP_LOCALE",
    "APP_CURRENCY",
    "DB_CONNECTION",
    "DATABASE_URL",
];

/// `base_path('.env')`.
pub fn env_path() -> PathBuf {
    laravel::config().app.base_path.join(".env")
}

/// `generateEnv($data)`: create the `.env` from `.env.example` (or empty) when there is none, then
/// write the submitted details into it.
pub async fn generate_env(data: &Map<String, Value>) -> laravel::Result<bool> {
    let env_path = env_path();

    let env_example_path = laravel::config().app.base_path.join(".env.example");

    if !env_path.exists() {
        if env_example_path.exists() {
            tokio::fs::copy(&env_example_path, &env_path).await?;
        } else {
            tokio::fs::write(&env_path, "").await?;
        }
    }

    update_env_variables(data).await
}

/// `getEnvVariable($key, $default)`: the value `key` has in the `.env`, or `default` when the
/// file cannot be read or does not set it.
pub fn get_env_variable(key: &str, default: Option<&str>) -> Option<String> {
    let Ok(contents) = std::fs::read_to_string(env_path()) else {
        return default.map(str::to_owned);
    };

    let lines: Vec<&str> = contents.split_inclusive('\n').collect();

    resolve_env_variable(&lines, key, default)
}

/// `EnvironmentManager::resolveEnvVariable($lines, $key, $default)`: the value `key` has in the
/// given `.env` lines, or `default` when no line sets it.
///
/// Blank lines and `#` comments are skipped, a line is split on its first `=` only (so a value
/// may itself contain `=`), the key matches exactly after trimming, and the value is trimmed and
/// stripped of surrounding double quotes.
pub fn resolve_env_variable(lines: &[&str], key: &str, default: Option<&str>) -> Option<String> {
    for line in lines {
        let line = trim(line);

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        let Some((name, value)) = line.split_once('=') else {
            continue;
        };

        if trim(name) == key {
            return Some(trim(value).trim_matches('"').to_owned());
        }
    }

    default.map(str::to_owned)
}

/// `updateEnvVariable($key, $value, $addQuotes)`: replace the line that sets `key` in the `.env`.
///
/// A carriage return or newline in the value would let it write further `.env` lines of its own,
/// so they are stripped before the value is placed. A value with whitespace, or any value when
/// `add_quotes`, is written in double quotes. A key the file does not set is left out, as
/// Bagisto's `preg_replace` leaves it.
pub fn update_env_variable(key: &str, value: &str, add_quotes: bool) -> std::io::Result<()> {
    let path = env_path();

    let data = std::fs::read_to_string(&path)?;

    let mut value: String = value
        .chars()
        .filter(|character| !matches!(character, '\r' | '\n'))
        .collect();

    if add_quotes || value.chars().any(is_pcre_space) {
        value = format!("\"{value}\"");
    }

    let prefix = format!("{key}=");

    let data: String = data
        .split_inclusive('\n')
        .map(|line| {
            if !line.starts_with(&prefix) {
                return line.to_owned();
            }

            let ending = if line.ends_with('\n') { "\n" } else { "" };

            format!("{key}={value}{ending}")
        })
        .collect();

    std::fs::write(&path, data)
}

/// `updateEnvVariables($data)`: write the application details (when `app_name` is given) and the
/// database details (when `db_hostname` is given) of an installer form into the `.env`.
///
/// A detail the form leaves out of a group it sent fails the request, as PHP's undefined array key
/// does under Laravel's error handler; a write that fails is reported and answers `false`.
pub async fn update_env_variables(data: &Map<String, Value>) -> laravel::Result<bool> {
    let mut env_params: Vec<(&str, String)> = Vec::new();

    if is_set(data, "app_name") {
        env_params.push(("APP_NAME", php_string(data.get("app_name"))));
        env_params.push(("APP_URL", php_string(Some(required(data, "app_url")?))));
        env_params.push(("APP_CURRENCY", php_string(Some(required(data, "app_currency")?))));
        env_params.push(("APP_LOCALE", php_string(Some(required(data, "app_locale")?))));
        env_params.push(("APP_TIMEZONE", php_string(Some(required(data, "app_timezone")?))));
    }

    if is_set(data, "db_hostname") {
        let host = php_string(data.get("db_hostname"));
        let database = php_string(Some(required(data, "db_name")?));
        let prefix = php_string(data.get("db_prefix"));
        let username = php_string(Some(required(data, "db_username")?));
        let password = php_string(Some(required(data, "db_password")?));
        let connection = php_string(Some(required(data, "db_connection")?));
        let port = php_int(required(data, "db_port")?).to_string();

        let url = database_url(&connection, &host, &port, &database, &username, &password);

        env_params.push(("DB_HOST", host));
        env_params.push(("DB_DATABASE", database));
        env_params.push(("DB_PREFIX", prefix));
        env_params.push(("DB_USERNAME", username));
        env_params.push(("DB_PASSWORD", password));
        env_params.push(("DB_CONNECTION", connection));
        env_params.push(("DB_PORT", port));
        env_params.push(("DATABASE_URL", url));
    }

    for (key, value) in env_params {
        if let Err(error) = update_env_variable(key, &value, false) {
            laravel::report(error);

            return Ok(false);
        }
    }

    Ok(true)
}

/// The `DATABASE_URL` the Rust application connects with, for the database details Bagisto keeps
/// in `DB_CONNECTION`, `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME` and `DB_PASSWORD`.
pub fn database_url(
    connection: &str,
    host: &str,
    port: &str,
    database: &str,
    username: &str,
    password: &str,
) -> String {
    let scheme = match connection {
        "pgsql" => "postgres",
        "mariadb" => "mariadb",
        _ => "mysql",
    };

    let credentials = match (username.is_empty(), password.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!("{}@", php::rawurlencode(username)),
        (false, false) => format!("{}:{}@", php::rawurlencode(username), php::rawurlencode(password)),
    };

    let port = if port.is_empty() {
        String::new()
    } else {
        format!(":{port}")
    };

    format!("{scheme}://{credentials}{host}{port}/{}", php::rawurlencode(database))
}

/// `loadEnvConfigs()`: point the running application at the database the `.env` now names.
///
/// Bagisto purges the connection, sets its configuration from the `.env` and reconnects; here the
/// connection `DB_CONNECTION` names is registered again with the `.env`'s `DATABASE_URL` and
/// becomes the default for the rest of the process, so this and later installer requests use it.
/// The cache stores look their connection up on every use, so there is nothing to forget.
///
/// The application settings Bagisto also reloads (`app.name`, `app.url`, `app.locale`, ...) are
/// fixed when the Rust application boots; the installer steps that need them read the `.env`.
pub fn load_env_configs() -> laravel::Result<()> {
    let manager = laravel::db::manager();

    let current = manager.default_connection_name();

    let name = get_env_variable("DB_CONNECTION", None)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| current.clone());

    let Some(url) = get_env_variable("DATABASE_URL", None).filter(|url| !url.is_empty()) else {
        manager.purge(&name);

        return Ok(());
    };

    ensure_supported_database(&url)?;

    let mut config = ConnectionConfig::new(url);

    if let Ok(previous) = manager.configuration(&current) {
        config.max_connections = previous.max_connections;
        config.time_precision = previous.time_precision;
        config.acquire_timeout = previous.acquire_timeout;
        config.idle_timeout = previous.idle_timeout;
        config.max_lifetime = previous.max_lifetime;
    }

    manager.add_connection(&name, config);

    manager.set_default_connection(name);

    Ok(())
}

/// Refuse a database the port does not run on before anything connects to it or migrates it:
/// Bagisto also installs onto MySQL and MariaDB, the port onto PostgreSQL alone.
pub fn ensure_supported_database(url: &str) -> laravel::Result<()> {
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        return Ok(());
    }

    let driver = url.split_once("://").map_or(url, |(scheme, _)| scheme);

    Err(laravel::Error::msg(format!(
        "The {driver} database driver is not supported: Bagisto runs on PostgreSQL (pgsql) only."
    )))
}

/// PHP's `isset($data[$key])`: present and not null.
fn is_set(data: &Map<String, Value>, key: &str) -> bool {
    data.get(key).is_some_and(|value| !value.is_null())
}

/// `$data[$key]`, failing like PHP's undefined array key under Laravel's error handler.
fn required<'a>(data: &'a Map<String, Value>, key: &str) -> laravel::Result<&'a Value> {
    data.get(key)
        .ok_or_else(|| laravel::Error::msg(format!("Undefined array key \"{key}\"")))
}

/// PHP's `(string) $value` for a request value: `null` and `false` are empty, `true` is `1`.
pub fn php_string(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => String::new(),
        Some(Value::Bool(true)) => String::from("1"),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Array(_)) => String::from("Array"),
        Some(Value::Object(_)) => String::from("Array"),
    }
}

/// PHP's `(int) $value`: the leading integer of a string, `0` when there is none.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|number| number as i64))
            .unwrap_or(0),
        Value::Bool(flag) => i64::from(*flag),
        Value::String(text) => {
            let text = text.trim_start();
            let (sign, digits) = match text.strip_prefix('-') {
                Some(rest) => (-1, rest),
                None => (1, text.strip_prefix('+').unwrap_or(text)),
            };
            let digits: String = digits.chars().take_while(char::is_ascii_digit).collect();

            digits.parse::<i64>().map_or(0, |number| sign * number)
        }
        _ => 0,
    }
}

/// PCRE's `\s`: space, tab, newline, vertical tab, form feed and carriage return.
fn is_pcre_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// PHP's `trim($value)`.
fn trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}
