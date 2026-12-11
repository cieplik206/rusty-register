//! The events `Webkul\Checkout\Cart` announces its work with (`checkout.cart.*`).

use laravel::event::Event;

use crate::models::checkout::{Cart, CartItem};

/// `checkout.cart.add.before`: a product is about to go into the cart.
#[derive(Event)]
pub struct CartItemAdding {
    pub product_id: u32,
}

/// `checkout.cart.add.after`: a product went into the cart.
#[derive(Event)]
pub struct CartItemAdded {
    pub cart: Cart,
}

/// `checkout.cart.delete.before`: a cart item is about to be removed.
#[derive(Event)]
pub struct CartItemDeleting {
    pub item_id: u32,
}

/// `checkout.cart.delete.after`: a cart item was removed.
#[derive(Event)]
pub struct CartItemDeleted {
    pub item_id: u32,
}

/// `checkout.cart.update.before`: a cart item is about to take a new quantity.
#[derive(Event)]
pub struct CartItemUpdating {
    pub item: CartItem,
}

/// `checkout.cart.update.after`: a cart item was written with its new quantity.
#[derive(Event)]
pub struct CartItemUpdated {
    pub item: CartItem,
}

/// `checkout.cart.collect.totals.before`.
#[derive(Event)]
pub struct CartTotalsCollecting {
    pub cart: Cart,
}

/// `checkout.cart.collect.totals.after`.
#[derive(Event)]
pub struct CartTotalsCollected {
    pub cart: Cart,
}

/// `checkout.cart.calculate.items.tax.before`.
#[derive(Event)]
pub struct CartItemsTaxCalculating {
    pub cart: Cart,
}

/// `checkout.cart.calculate.items.tax.after`.
#[derive(Event)]
pub struct CartItemsTaxCalculated {
    pub cart: Cart,
}

/// `checkout.cart.calculate.shipping.tax.before`.
#[derive(Event)]
pub struct CartShippingTaxCalculating {
    pub cart: Cart,
}

/// `checkout.cart.calculate.shipping.tax.after`.
#[derive(Event)]
pub struct CartShippingTaxCalculated {
    pub cart: Cart,
}

/// `checkout.cart.validate.items.before`.
#[derive(Event)]
pub struct CartItemsValidating {
    pub cart: Cart,
}

/// `checkout.cart.validate.items.after`.
#[derive(Event)]
pub struct CartItemsValidated {
    pub cart: Cart,
}

/// `checkout.cart.destroy.before`: the cart row is about to be deleted.
#[derive(Event)]
pub struct CartDestroying {
    pub cart_id: u32,
}

/// `checkout.cart.destroy.after`: the cart row was deleted.
#[derive(Event)]
pub struct CartDestroyed {
    pub cart_id: u32,
}

/// `checkout.load.index`: the checkout page is about to load.
#[derive(Event)]
pub struct CheckoutLoading;
