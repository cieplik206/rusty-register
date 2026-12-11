//! Port of `Webkul\Shop\Mail\ContactUs`: a shopper's message from the contact page, to the admin.

use laravel::mail::{Address, Mailable, Message};
use laravel::view::{data, view};
use serde_json::Value;

use super::sender;
use crate::support::core::{self, config::display};
use crate::support::translator::trans;
use crate::support::views::view_name;

/// The contact form's `name`, `email`, `contact` and `message`.
pub struct ContactUs {
    pub contact_us: Value,
}

impl Mailable for ContactUs {
    /// `envelope()` and `content()`: to the store's admin address, titled with the sender's name.
    fn build(&self) -> laravel::Result<Message> {
        let mut message = sender(Message::new());

        if let Some(core) = core::try_current() {
            let admin = core.admin_email_details();

            message = message.to(Address::new(admin.email).with_name(admin.name));
        }

        Ok(message
            .subject(format!(
                "{} {} {}",
                trans("shop::app.emails.contact-us.inquiry-from", &[]),
                display(&self.contact_us["name"]),
                trans("shop::app.emails.contact-us.contact-from", &[]),
            ))
            .view(view(
                view_name("shop::emails.contact-us"),
                data! { contactUs => self.contact_us.clone() },
            )))
    }
}
