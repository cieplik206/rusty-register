//! The events return requests fire (`customer.rma.request.*`, `sales.rma.request.*`), and those of
//! the admin RMA resources (`sales.rma.rma-status.*`, `sales.rma.reason.*`, `sales.rma.rules.*`,
//! `sales.rma.custom-field.*`).

use laravel::event::Event;
use serde_json::Value;

use crate::models::{RMA, RMACustomField, RMAReason, RMARule, RMAStatus};

/// `customer.rma.request.create.before`: a request is about to be filed with this data.
#[derive(Event)]
pub struct RmaRequestCreating {
    pub data: Value,
}

/// `customer.rma.request.create.after`: a request was filed.
#[derive(Event)]
pub struct RmaRequestCreated {
    pub rma: RMA,
}

/// `customer.rma.request.update.before`: the request with this id is about to change status.
#[derive(Event)]
pub struct RmaRequestUpdating {
    pub id: u32,
}

/// `customer.rma.request.update.after`: the request changed status.
#[derive(Event)]
pub struct RmaRequestUpdated {
    pub rma: RMA,
}

/// `sales.rma.request.create.before`: the store admin is about to file a request with this data.
#[derive(Event)]
pub struct AdminRmaRequestCreating {
    pub data: Value,
}

/// `sales.rma.request.create.after`: the store admin filed a request.
#[derive(Event)]
pub struct AdminRmaRequestCreated {
    pub rma: RMA,
}

/// The `<prefix>.create.before` / `.create.after` / `.update.before` / `.update.after` /
/// `.delete.before` / `.delete.after` events an admin RMA resource fires.
macro_rules! resource_events {
    ($prefix:literal, $model:ty, $field:ident: $creating:ident, $created:ident, $updating:ident, $updated:ident, $deleting:ident, $deleted:ident) => {
        #[doc = concat!("`", $prefix, ".create.before`.")]
        #[derive(Event)]
        pub struct $creating;

        #[doc = concat!("`", $prefix, ".create.after`.")]
        #[derive(Event)]
        pub struct $created {
            pub $field: $model,
        }

        #[doc = concat!("`", $prefix, ".update.before`: the record with this id is about to change.")]
        #[derive(Event)]
        pub struct $updating {
            pub id: u32,
        }

        #[doc = concat!("`", $prefix, ".update.after`.")]
        #[derive(Event)]
        pub struct $updated {
            pub $field: $model,
        }

        #[doc = concat!("`", $prefix, ".delete.before`: the record with this id is about to be deleted.")]
        #[derive(Event)]
        pub struct $deleting {
            pub id: u32,
        }

        #[doc = concat!("`", $prefix, ".delete.after`: the record with this id was deleted.")]
        #[derive(Event)]
        pub struct $deleted {
            pub id: u32,
        }
    };
}

resource_events!("sales.rma.rma-status", RMAStatus, status: RmaStatusCreating, RmaStatusCreated, RmaStatusUpdating, RmaStatusUpdated, RmaStatusDeleting, RmaStatusDeleted);

resource_events!("sales.rma.reason", RMAReason, reason: RmaReasonCreating, RmaReasonCreated, RmaReasonUpdating, RmaReasonUpdated, RmaReasonDeleting, RmaReasonDeleted);

resource_events!("sales.rma.rules", RMARule, rule: RmaRuleCreating, RmaRuleCreated, RmaRuleUpdating, RmaRuleUpdated, RmaRuleDeleting, RmaRuleDeleted);

resource_events!("sales.rma.custom-field", RMACustomField, custom_field: RmaCustomFieldCreating, RmaCustomFieldCreated, RmaCustomFieldUpdating, RmaCustomFieldUpdated, RmaCustomFieldDeleting, RmaCustomFieldDeleted);
