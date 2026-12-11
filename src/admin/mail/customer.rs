//! Port of `packages/Webkul/Admin/src/Mail/Customer`: the emails about customers that the admin
//! receives.

use laravel::mail::{Address, Mailable, Message};
use laravel::view::{data, view};

use crate::models::customer::Customer;
use crate::shop::mail::customer::customer_view_data;
use crate::shop::mail::sender;
use crate::support::core;
use crate::support::translator::trans;
use crate::support::views::view_name;

/// Port of `Webkul\Admin\Mail\Customer\RegistrationNotification`: tells the admin a customer
/// registered.
pub struct RegistrationNotification {
    pub customer: Customer,
}

impl Mailable for RegistrationNotification {
    /// `envelope()` and `content()`: to the store's admin address.
    fn build(&self) -> laravel::Result<Message> {
        let admin = core::current().admin_email_details();

        Ok(sender(Message::new())
            .to(Address::new(admin.email).with_name(admin.name))
            .subject(trans("admin::app.emails.customers.registration.subject", &[]))
            .view(view(
                view_name("admin::emails.customers.registration"),
                data! { customer => customer_view_data(&self.customer)? },
            )))
    }
}
