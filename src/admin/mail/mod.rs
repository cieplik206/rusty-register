//! Bagisto's `Webkul\Admin\Mail`: the emails the admin panel sends.

pub mod admin;
pub mod customer;

pub use admin::*;

use laravel::mail::{Address, Message};

use crate::support::core;

/// `Webkul\Admin\Mail\Mailable::buildFrom`: the store's sender, as `getSenderEmailDetails()`
/// gives it.
pub(crate) fn sender(message: Message) -> Message {
    match core::try_current() {
        Some(core) => {
            let sender = core.sender_email_details();

            message.from(Address::new(sender.email).with_name(sender.name))
        }
        None => message,
    }
}
