//! The events Bagisto's Core settings dispatch as currencies and locales are created, updated and
//! deleted (`core.currency.*`, `core.locale.*`).

use laravel::event::Event;

use crate::models::core::{Currency, Locale};

/// Bagisto's `core.currency.create.before`: a currency is about to be created.
#[derive(Event)]
pub struct CurrencyCreating;

/// Bagisto's `core.currency.create.after`: a currency was created.
#[derive(Event)]
pub struct CurrencyCreated {
    pub currency: Currency,
}

/// Bagisto's `core.currency.update.before`, carrying the id of the currency about to be updated.
#[derive(Event)]
pub struct CurrencyUpdating {
    pub id: u32,
}

/// Bagisto's `core.currency.update.after`: a currency was updated.
#[derive(Event)]
pub struct CurrencyUpdated {
    pub currency: Currency,
}

/// Bagisto's `core.currency.delete.before`, carrying the id of the currency about to be deleted.
#[derive(Event)]
pub struct CurrencyDeleting {
    pub id: u32,
}

/// Bagisto's `core.currency.delete.after`, carrying the id of the deleted currency.
#[derive(Event)]
pub struct CurrencyDeleted {
    pub id: u32,
}

/// Bagisto's `core.locale.create.before`: a locale is about to be created.
#[derive(Event)]
pub struct LocaleCreating;

/// Bagisto's `core.locale.create.after`: a locale was created, with its stored logo.
#[derive(Event)]
pub struct LocaleCreated {
    pub locale: Locale,
}

/// Bagisto's `core.locale.update.before`, carrying the id of the locale about to be updated.
#[derive(Event)]
pub struct LocaleUpdating {
    pub id: u32,
}

/// Bagisto's `core.locale.update.after`: a locale was updated.
#[derive(Event)]
pub struct LocaleUpdated {
    pub locale: Locale,
}

/// Bagisto's `core.locale.delete.before`, carrying the id of the locale about to be deleted.
#[derive(Event)]
pub struct LocaleDeleting {
    pub id: u32,
}

/// Bagisto's `core.locale.delete.after`, carrying the id of the deleted locale.
#[derive(Event)]
pub struct LocaleDeleted {
    pub id: u32,
}
