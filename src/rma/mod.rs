//! Bagisto's `Webkul\RMA` package: what return requests do beyond their models. The models,
//! statuses, events and the rules and queries that need only the database live in the
//! `rusty-register-rma` crate; this module adds what reads the store's configuration, translations and
//! disks.

pub mod helper;
pub mod images;
pub mod repository;

pub use rusty_register_rma::{default_rma_resolution, default_rma_status, enums, events};
