//! Port of `packages/Webkul/Admin/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod acl;
mod appearance;
mod authentication;
mod catalog;
mod cms;
mod configuration;
mod customers;
mod dashboard;
mod extension_pages;
mod marketing;
mod notification;
mod notification_scope;
mod reporting;
mod sales;
mod screens;
mod settings;
mod user;
