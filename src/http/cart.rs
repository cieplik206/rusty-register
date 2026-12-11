//! The `Cart` facade of the current request: Bagisto resolves one `Cart` per request, built on the
//! visitor's session and the customer signed in, and every middleware and controller of the
//! request shares it.

use std::sync::{Arc, PoisonError, RwLock};

use laravel::prelude::*;
use serde_json::Value;

use crate::checkout::cart::{BUY_NOW_CARTS_KEY, Cart, CartSession};
use crate::models::customer::Customer;

/// The session keys the cart keeps its state under.
const CART_SESSION_KEYS: [&str; 2] = ["cart", BUY_NOW_CARTS_KEY];

#[derive(Default)]
struct Slot(RwLock<Option<Arc<Cart>>>);

async fn slot() -> Arc<Slot> {
    laravel::context::once(|| async { Arc::new(Slot::default()) }).await
}

/// Builds the request's cart from the visitor's session, for the customer signed in.
pub async fn install(session: &Session, customer: Option<Customer>) -> Arc<Cart> {
    let cart_session = CartSession::default();
    for key in CART_SESSION_KEYS {
        if let Some(value) = session.get::<Value>(key) {
            cart_session.put(key, value);
        }
    }

    let cart = Arc::new(Cart::new(cart_session, customer));
    *slot().await.0.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&cart));
    cart
}

/// `Cart::` in a controller: the request's cart, or a guest's cart of no session when no
/// middleware built one.
pub async fn cart() -> Arc<Cart> {
    let slot = slot().await;
    if let Some(cart) = slot.0.read().unwrap_or_else(PoisonError::into_inner).clone() {
        return cart;
    }

    let cart = Arc::new(Cart::new(
        CartSession::default(),
        crate::customer::current_customer().await,
    ));
    *slot.0.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&cart));
    cart
}

/// A new cart for the customer who just signed in or out, on the same session values, the way
/// the facade reads the guard afresh.
pub async fn reset_for(session: &Session, customer: Option<Customer>) -> Arc<Cart> {
    sync(session).await;
    install(session, customer).await
}

/// Writes what the cart changed of its session values back into the visitor's session.
pub async fn sync(session: &Session) {
    let Some(cart) = slot().await.0.read().unwrap_or_else(PoisonError::into_inner).clone() else {
        return;
    };

    for key in CART_SESSION_KEYS {
        match cart.session().get(key) {
            Some(value) if !value.is_null() => session.put(key, value),
            _ => session.forget(key),
        }
    }
}
