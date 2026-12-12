//! Port of the Pest suites of `packages/Webkul/{Checkout,Tax,Shipping,Rule,Payment,EUWithdrawal}/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod cart_address;
mod cart_events;
mod cart_item_tax;
mod cart_state;
mod cart_tax_address;
mod cart_without_a_cart;
mod commerce_contracts;
mod eu_withdrawal;
mod merge_cart;
mod minimum_order_amount;
mod payment_gateways;
mod payment_registry;
mod rule;
mod shipping;
mod tax;
