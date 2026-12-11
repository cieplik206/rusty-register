//! Bagisto's User package: the admin panel's staff accounts and their roles.

mod admin;
mod role;

pub use admin::{Admin, AdminFactory};
pub use role::{PermissionType, Role, RoleFactory};
