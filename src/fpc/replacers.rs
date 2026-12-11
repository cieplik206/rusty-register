//! Port of `packages/Webkul/FPC/src/Replacers` and Spatie's `CsrfTokenReplacer`: what a cached
//! page has swapped in for each visitor, the replacers `responsecache.replacers` lists.

use laravel::session::Session;
use serde_json::{Value, json};

use super::CachedPage;
use crate::models::checkout::Cart;
use crate::support::php;

/// Port of `Spatie\ResponseCache\Replacers\CsrfTokenReplacer`: a cached page never carries the
/// token of the visitor it was rendered for.
#[derive(Clone, Copy, Debug, Default)]
pub struct CsrfTokenReplacer;

impl CsrfTokenReplacer {
    const REPLACEMENT: &str = "<laravel-responsecache-csrf-token-here>";

    /// Port of `CsrfTokenReplacer::prepareResponseToCache`: the token swapped for a marker.
    pub fn prepare_response_to_cache(&self, response: &mut CachedPage, csrf_token: Option<&str>) {
        let Some(token) = csrf_token.filter(|token| !token.is_empty()) else {
            return;
        };

        if response.body.is_empty() || !response.body.contains(token) {
            return;
        }

        response.body = response.body.replace(token, Self::REPLACEMENT);
    }

    /// Port of `CsrfTokenReplacer::replaceInCachedResponse`: the marker swapped for the visitor's
    /// token.
    pub fn replace_in_cached_response(&self, response: &mut CachedPage, csrf_token: Option<&str>) {
        if response.body.is_empty() || !response.body.contains(Self::REPLACEMENT) {
            return;
        }

        let Some(token) = csrf_token.filter(|token| !token.is_empty()) else {
            return;
        };

        response.body = response.body.replace(Self::REPLACEMENT, token);
    }
}

/// Port of `Webkul\FPC\Replacers\FlashMessagesReplacer`: a cached page shows the visitor's own
/// flash messages.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlashMessagesReplacer;

impl FlashMessagesReplacer {
    const REPLACEMENT: &str = "'<bagisto-response-cache-session-flashes>'";

    /// Port of `FlashMessagesReplacer::replaceInCachedResponse`: the marker replaced with the
    /// session's `success`, `warning`, `error` and `info` flashes as JSON.
    pub fn replace_in_cached_response(&self, response: &mut CachedPage, session: Option<&Session>) {
        if !response.body.contains(Self::REPLACEMENT) {
            return;
        }

        let mut flashes = Vec::new();

        if let Some(session) = session {
            for r#type in ["success", "warning", "error", "info"] {
                if session.has(r#type) {
                    flashes.push(json!({
                        "type": r#type,
                        "message": session.get::<Value>(r#type).unwrap_or(Value::Null),
                    }));
                }
            }
        }

        let flashes = flashes
            .iter()
            .map(|flash| {
                format!(
                    "{{\"type\":{},\"message\":{}}}",
                    php::json_encode(&flash["type"]),
                    php::json_encode(&flash["message"])
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        response.body = response.body.replace(Self::REPLACEMENT, &format!("[{flashes}]"));
    }
}

/// Port of `Webkul\FPC\Replacers\MiniCartReplacer`: seeds the mini cart of a cached page.
#[derive(Clone, Copy, Debug, Default)]
pub struct MiniCartReplacer;

impl MiniCartReplacer {
    const REPLACEMENT: &str = "'<bagisto-response-cache-mini-cart>'";

    /// Port of `MiniCartReplacer::replaceInCachedResponse`: replaces the mini cart marker with an
    /// empty cart, or with `null` when the visitor's cart (its `items` loaded) holds items.
    pub fn replace_in_cached_response(&self, response: &mut CachedPage, cart: Option<&Cart>) {
        if !response.body.contains(Self::REPLACEMENT) {
            return;
        }

        response.body = response.body.replace(Self::REPLACEMENT, Self::seed(cart));
    }

    /// Port of `MiniCartReplacer::seed`: an empty cart is seeded outright, so only a visitor who
    /// has items pays for the request that fetches them.
    fn seed(cart: Option<&Cart>) -> &'static str {
        let has_items = cart
            .and_then(|cart| cart.items.try_loaded())
            .is_some_and(|items| !items.is_empty());

        if has_items {
            "null"
        } else {
            r#"{"items_qty":0,"items":[]}"#
        }
    }
}
