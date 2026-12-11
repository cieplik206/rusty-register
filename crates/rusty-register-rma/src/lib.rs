//! Bagisto's `Webkul\RMA` package without the store around it: the models of return requests,
//! their statuses and events, and the rules and queries that need only the database and the
//! application clock. What reads the store's configuration, translations or disks stays in the
//! application, which passes those values in.

pub mod enums;
pub mod events;
pub mod helper;
pub mod models;
pub mod repository;
pub mod return_period;

/// Port of `Webkul\RMA\Enums\DefaultRMAStatusEnum`: the statuses the package seeds, by id.
pub mod default_rma_status {
    /// `DefaultRMAStatusEnum::PENDING`.
    pub const PENDING: u32 = 1;
}

/// Port of `Webkul\RMA\Enums\DefaultRMAResolution`: what a customer asks for an item.
pub mod default_rma_resolution {
    /// `DefaultRMAResolution::RETURN`.
    pub const RETURN: &str = "return";

    /// `DefaultRMAResolution::CANCEL_ITEMS`.
    pub const CANCEL_ITEMS: &str = "cancel_items";
}
