//! Port of the payment gateway packages' tests: `packages/Webkul/{Stripe,PayGlocal,PayU,Paypal,
//! Razorpay,PhonePe}/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod payment_helpers;
mod signatures;

mod pay_glocal;
mod pay_u;
mod paypal;
mod phone_pe;
mod razorpay;
mod stripe;
