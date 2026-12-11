//! Port of `packages/Webkul/Sales/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod unit;
