//! Bagisto's models, one module per package: `src/models/sales` holds `Webkul\Sales\Models`.
//! A package's main model often shares the package's name, as `product::Product` does.
#![allow(clippy::module_inception)]

pub mod attribute;
pub mod booking_product;
pub mod cart_rule;
pub mod catalog_rule;
pub mod category;
pub mod checkout;
pub mod cms;
pub mod core;
pub mod customer;
pub mod data_grid;
pub mod data_transfer;
pub mod eu_withdrawal;
mod fake;
pub mod gdpr;
pub mod inventory;
pub mod marketing;
pub mod notification;
pub mod omnibus;
pub mod product;
pub use rusty_register_rma::models as rma;
pub mod sales;
pub mod sitemap;
pub mod social_login;
pub mod tax;
pub mod theme;
pub mod user;
