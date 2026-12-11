//! Port of `Webkul\Installer\Helpers\ServerRequirements`.
//!
//! Bagisto checks the PHP version and the PHP extensions it needs. The Rust application is one
//! binary with every counterpart of those extensions (cURL, DOM and XML parsing, GD, intl, PDO,
//! sessions, ...) compiled in, so each requirement is met by the binary that runs the check; the
//! page keeps stating the PHP minimum Bagisto shows.

use serde_json::{Map, Value, json};

/// The PHP extensions Bagisto requires, whose names key the `server-requirements.*` labels.
const EXTENSIONS: [&str; 17] = [
    "calendar",
    "ctype",
    "curl",
    "dom",
    "fileinfo",
    "filter",
    "gd",
    "hash",
    "intl",
    "json",
    "mbstring",
    "openssl",
    "pcre",
    "pdo",
    "session",
    "tokenizer",
    "xml",
];

/// `validate()`: `requirements.php.<extension>` for each requirement, and `errors` when one is
/// missing.
pub fn validate() -> Value {
    let php: Map<String, Value> = EXTENSIONS
        .iter()
        .map(|extension| ((*extension).to_owned(), Value::Bool(true)))
        .collect();

    json!({ "requirements": { "php": php } })
}

/// `ServerRequirements::MIN_PHP_VERSION`, which the requirements page states.
const MIN_PHP_VERSION: &str = "8.3.0";

/// `checkPHPversion()`: the page keeps Bagisto's stated minimum, which the running binary meets by
/// construction; `full` and `current` name the Rust toolchain it was built for.
pub fn check_php_version() -> Value {
    let current = env!("CARGO_PKG_RUST_VERSION");

    json!({
        "full": current,
        "current": current,
        "minimum": MIN_PHP_VERSION,
        "supported": true,
    })
}
