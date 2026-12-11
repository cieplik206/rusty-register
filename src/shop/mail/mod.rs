//! Bagisto's `Webkul\Shop\Mail`: the emails the storefront sends.

pub mod contact_us;
pub mod customer;
pub mod gdpr;
pub mod order;
pub mod rma;

pub use customer::{NoteNotification, ResetPasswordNotification, UpdatePasswordNotification};
pub use order::{
    CanceledNotification, CommentedNotification, CreatedNotification, InvoicedNotification, RefundedNotification,
    ShippedNotification,
};

use laravel::mail::{Address, Message};

use crate::support::core;

/// `Webkul\Shop\Mail\Mailable::buildFrom`: the store's sender, as `getSenderEmailDetails()` gives
/// it.
pub(crate) fn sender(message: Message) -> Message {
    match core::try_current() {
        Some(core) => {
            let sender = core.sender_email_details();

            message.from(Address::new(sender.email).with_name(sender.name))
        }
        None => message,
    }
}
