//! The events Bagisto's admin settings dispatch as exchange rates, channels, inventory sources,
//! taxes, roles and admin users are created, updated and deleted (`core.exchange_rate.*`,
//! `core.channel.*`, `inventory.inventory_source.*`, `tax.category.*`, `tax.rate.*`,
//! `user.role.*`, `user.admin.*`), and the password events of both guards.

use laravel::event::Event;

use crate::models::core::{Channel, CurrencyExchangeRate};
use crate::models::customer::Customer;
use crate::models::inventory::InventorySource;
use crate::models::tax::{TaxCategory, TaxRate};
use crate::models::user::{Admin, Role};

/// Bagisto's `core.exchange_rate.create.before`: an exchange rate is about to be created.
#[derive(Event)]
pub struct ExchangeRateCreating;

/// Bagisto's `core.exchange_rate.create.after`: an exchange rate was created.
#[derive(Event)]
pub struct ExchangeRateCreated {
    pub exchange_rate: CurrencyExchangeRate,
}

/// Bagisto's `core.exchange_rate.update.before`, carrying the id of the rate about to be updated.
#[derive(Event)]
pub struct ExchangeRateUpdating {
    pub id: u32,
}

/// Bagisto's `core.exchange_rate.update.after`: an exchange rate was updated.
#[derive(Event)]
pub struct ExchangeRateUpdated {
    pub exchange_rate: CurrencyExchangeRate,
}

/// Bagisto's `core.exchange_rate.delete.before`, carrying the id of the rate about to be deleted.
#[derive(Event)]
pub struct ExchangeRateDeleting {
    pub id: u32,
}

/// Bagisto's `core.exchange_rate.delete.after`, carrying the id of the deleted rate.
#[derive(Event)]
pub struct ExchangeRateDeleted {
    pub id: u32,
}

/// Bagisto's `core.channel.create.before`: a channel is about to be created.
#[derive(Event)]
pub struct ChannelCreating;

/// Bagisto's `core.channel.create.after`: a channel was created.
#[derive(Event)]
pub struct ChannelCreated {
    pub channel: Channel,
}

/// Bagisto's `core.channel.update.after`: a channel was updated. (`core.channel.update.before` is
/// `ChannelUpdating`; Prettus' `RepositoryEntityUpdated` for channels is `ChannelUpdated`.)
#[derive(Event)]
pub struct ChannelSaved {
    pub channel: Channel,
}

/// Bagisto's `core.channel.delete.before`, carrying the id of the channel about to be deleted.
#[derive(Event)]
pub struct ChannelDeleting {
    pub id: u32,
}

/// Bagisto's `core.channel.delete.after`, carrying the id of the deleted channel.
#[derive(Event)]
pub struct ChannelDeleted {
    pub id: u32,
}

/// Bagisto's `inventory.inventory_source.create.before`: an inventory source is about to be
/// created.
#[derive(Event)]
pub struct InventorySourceCreating;

/// Bagisto's `inventory.inventory_source.create.after`: an inventory source was created.
#[derive(Event)]
pub struct InventorySourceCreated {
    pub inventory_source: InventorySource,
}

/// Bagisto's `inventory.inventory_source.update.before`, carrying the id of the source about to be
/// updated.
#[derive(Event)]
pub struct InventorySourceUpdating {
    pub id: u32,
}

/// Bagisto's `inventory.inventory_source.update.after`: an inventory source was updated.
#[derive(Event)]
pub struct InventorySourceUpdated {
    pub inventory_source: InventorySource,
}

/// Bagisto's `inventory.inventory_source.delete.before`, carrying the id of the source about to be
/// deleted.
#[derive(Event)]
pub struct InventorySourceDeleting {
    pub id: u32,
}

/// Bagisto's `inventory.inventory_source.delete.after`, carrying the id of the deleted source.
/// The product flat rows' quantities are recomputed after it.
#[derive(Event)]
pub struct InventorySourceDeleted {
    pub id: u32,
}

/// Bagisto's `tax.category.create.before`: a tax category is about to be created.
#[derive(Event)]
pub struct TaxCategoryCreating;

/// Bagisto's `tax.category.create.after`: a tax category was created with its rates.
#[derive(Event)]
pub struct TaxCategoryCreated {
    pub tax_category: TaxCategory,
}

/// Bagisto's `tax.category.update.before`, carrying the id of the category about to be updated.
#[derive(Event)]
pub struct TaxCategoryUpdating {
    pub id: u32,
}

/// Bagisto's `tax.category.update.after`: a tax category was updated with its rates.
#[derive(Event)]
pub struct TaxCategoryUpdated {
    pub tax_category: TaxCategory,
}

/// Bagisto's `tax.category.delete.before`, carrying the id of the category about to be deleted.
#[derive(Event)]
pub struct TaxCategoryDeleting {
    pub id: u32,
}

/// Bagisto's `tax.category.delete.after`, carrying the id of the deleted category.
#[derive(Event)]
pub struct TaxCategoryDeleted {
    pub id: u32,
}

/// Bagisto's `tax.rate.create.before`: a tax rate is about to be created.
#[derive(Event)]
pub struct TaxRateCreating;

/// Bagisto's `tax.rate.create.after`: a tax rate was created.
#[derive(Event)]
pub struct TaxRateCreated {
    pub tax_rate: TaxRate,
}

/// Bagisto's `tax.rate.update.before`, carrying the id of the rate about to be updated.
#[derive(Event)]
pub struct TaxRateUpdating {
    pub id: u32,
}

/// Bagisto's `tax.rate.update.after`: a tax rate was updated.
#[derive(Event)]
pub struct TaxRateUpdated {
    pub tax_rate: TaxRate,
}

/// Bagisto's `tax.rate.delete.before`, carrying the id of the rate about to be deleted.
#[derive(Event)]
pub struct TaxRateDeleting {
    pub id: u32,
}

/// Bagisto's `tax.rate.delete.after`, carrying the id of the deleted rate.
#[derive(Event)]
pub struct TaxRateDeleted {
    pub id: u32,
}

/// Bagisto's `user.role.create.before`: a role is about to be created.
#[derive(Event)]
pub struct RoleCreating;

/// Bagisto's `user.role.create.after`: a role was created.
#[derive(Event)]
pub struct RoleCreated {
    pub role: Role,
}

/// Bagisto's `user.role.update.before`, carrying the id of the role about to be updated.
#[derive(Event)]
pub struct RoleUpdating {
    pub id: u32,
}

/// Bagisto's `user.role.update.after`: a role was updated.
#[derive(Event)]
pub struct RoleUpdated {
    pub role: Role,
}

/// Bagisto's `user.role.delete.before`, carrying the id of the role about to be deleted.
#[derive(Event)]
pub struct RoleDeleting {
    pub id: u32,
}

/// Bagisto's `user.role.delete.after`, carrying the id of the deleted role.
#[derive(Event)]
pub struct RoleDeleted {
    pub id: u32,
}

/// Bagisto's `user.admin.create.before`: an admin user is about to be created.
#[derive(Event)]
pub struct AdminCreating;

/// Bagisto's `user.admin.create.after`: an admin user was created.
#[derive(Event)]
pub struct AdminCreated {
    pub admin: Admin,
}

/// Bagisto's `user.admin.update.before`, carrying the id of the admin user about to be updated.
#[derive(Event)]
pub struct AdminUpdating {
    pub id: u32,
}

/// Bagisto's `user.admin.update.after`: an admin user was updated.
#[derive(Event)]
pub struct AdminUpdated {
    pub admin: Admin,
}

/// Bagisto's `user.admin.delete.before`, carrying the id of the admin user about to be deleted.
#[derive(Event)]
pub struct AdminDeleting {
    pub id: u32,
}

/// Bagisto's `user.admin.delete.after`, carrying the id of the deleted admin user.
#[derive(Event)]
pub struct AdminDeleted {
    pub id: u32,
}

/// Bagisto's `admin.password.update.after`: an admin changed their own or another admin's
/// password. Bagisto's `Admin\Listeners\Admin::afterPasswordUpdated` does nothing with it.
#[derive(Event)]
pub struct AdminPasswordUpdated {
    pub admin: Admin,
}

/// Laravel's `Illuminate\Auth\Events\PasswordReset`: a customer or an admin chose a new password
/// through a reset link.
#[derive(Event)]
pub struct PasswordReset {
    pub user: PasswordResetUser,
}

/// The user `PasswordReset` carries, from either guard.
pub enum PasswordResetUser {
    Customer(Customer),
    Admin(Admin),
}
