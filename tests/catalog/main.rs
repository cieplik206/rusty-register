//! Port of the Pest suites of `packages/Webkul/{Product,Category,Omnibus,Marketing,FPC,Customer}/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod category;
mod customer;
mod fpc;
mod marketing;
mod omnibus;
mod product;
