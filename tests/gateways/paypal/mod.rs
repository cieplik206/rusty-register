//! Port of `packages/Webkul/Paypal/tests`.

mod paypal_smart_button;
mod paypal_standard;
mod paypal_standard_ipn;

use app::models::checkout::Cart;
use app::payment::paypal::standard::INTENT_KEY;
use serde_json::{Value, json};

use crate::payment_helpers::cart_session;
use crate::support::merge;

/// `withSession([StandardController::INTENT_KEY => $cartId])` on a request the facade's cart rides
/// along with.
pub fn with_intent(cart: &Cart, cart_id: u32) -> Value {
    merge(cart_session(cart), json!({ INTENT_KEY: cart_id }))
}
