//! Port of `Webkul\MagicAI\ProviderError`.

use laravel::http::client;
use serde_json::Value;

/// `MESSAGE_KEYS`: where providers put the reason they refused a request.
const MESSAGE_KEYS: [&str; 3] = ["error.message", "message", "error"];

/// `ProviderError::message($e)`: the message to show for a failed AI request. For a response a
/// provider refused, the trimmed message its body carries under `error.message`, `message` or
/// `error`; otherwise (or when the body carries none) the error's own message.
pub fn message(error: &laravel::Error) -> String {
    let Some(response) = error.downcast_ref::<client::Error>().and_then(client::Error::response) else {
        return error.to_string();
    };

    let body = response.json::<Value>().unwrap_or(Value::Null);

    MESSAGE_KEYS
        .iter()
        .filter_map(|key| key.split('.').try_fold(&body, |value, segment| value.get(segment)))
        .filter_map(Value::as_str)
        .map(|message| message.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']))
        .find(|message| !message.is_empty())
        .map_or_else(|| error.to_string(), str::to_owned)
}
