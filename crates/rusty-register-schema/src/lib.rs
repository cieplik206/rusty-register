//! The application's migrations as a crate of their own, for the tests of the crates split out of
//! the application: they build Bagisto's real schema without compiling the application.
//!
//! A test database is rebuilt whenever the crate declaring its migrations recompiles. This crate
//! recompiles only when a migration changes, so editing a rule or a query keeps the test databases.

#[path = "../../../src/support/migrations.rs"]
mod migration_helpers;

/// `crate::support::migrations`, as the migrations name the application's helpers.
mod support {
    pub(crate) use super::migration_helpers as migrations;
}

laravel::db::migrations!(pub fn migrations = "../../database/migrations");
