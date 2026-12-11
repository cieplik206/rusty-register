//! The admin panel, under `config('app.admin_url')`.

pub mod account;
pub mod appearance;
pub mod catalog;
pub mod cms;
pub mod command_palette;
pub mod configuration;
pub mod customers;
pub mod dashboard;
pub mod data_grid;
pub mod forget_password;
pub mod help;
pub mod magic_ai;
pub mod marketing;
pub mod notifications;
pub mod reporting;
pub mod reset_password;
pub mod rma;
pub mod sales;
pub mod saved_filters;
pub mod sessions;
pub mod settings;
pub mod tinymce;
pub mod two_factor;

use laravel::prelude::*;

use crate::support::routes;

/// `GET /admin`.
pub async fn index() -> laravel::Result<Redirect> {
    routes::redirect("admin.session.create")
}
