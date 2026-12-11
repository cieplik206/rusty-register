//! Port of the platform packages' tests: `packages/Webkul/{Core,DataGrid,Installer,Theme}/tests`
//! and `tests/Unit`.

#![recursion_limit = "256"]
#![allow(non_snake_case)]

// `#[laravel::test]` builds its application with `::app::testing::create`.
extern crate rusty_register as app;

#[path = "../support/mod.rs"]
mod support;

mod data_grid;
mod installer;
mod root;
mod t_core;
mod theme;
