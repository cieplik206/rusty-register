//! Port of `packages/Webkul/Shop/tests`.

#![recursion_limit = "256"]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod api;
mod blade_echo;
mod blog;
mod carousel;
mod category_image_template;
mod checkout;
mod component_attribute_bag;
mod customers;
mod fixtures;
mod footer_copyright;
mod footer_links;
mod header_categories;
mod home_page;
mod image_cache_response;
mod image_cache_template;
mod login_page;
mod maintenance_mode;
mod product;
mod product_image_template;
mod registration_page;
mod static_content_media;
mod storefront_fallback;
mod swatch_image_template;
