//! Port of `packages/Webkul/Admin/src/Listeners/Customer.php`: the admin is mailed of each
//! customer created, when the store asks for it.

use laravel::event::{Event, listener};
use laravel::mail;

use super::mail::customer::RegistrationNotification;
use crate::events::CustomerCreated;
use crate::support::core;
use crate::support::core::config::is_truthy;

/// `customer.create.after` → `Customer::afterCreated`.
#[listener]
pub async fn mail_admin_of_customer_created(event: Event<CustomerCreated>) -> laravel::Result<()> {
    if !is_truthy(&core::current().config_data(
        "emails.general.notifications.emails.general.notifications.customer_registration_confirmation_mail_to_admin",
    )) {
        return Ok(());
    }

    if let Err(error) = mail::queue(RegistrationNotification {
        customer: event.customer.clone(),
    })
    .await
    {
        tracing::error!("{error}");
    }

    Ok(())
}
