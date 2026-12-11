//! The listeners of the customer account events that send email: `Webkul\Shop\Listeners\Customer`
//! (`afterCreated`, `afterPasswordUpdated`, `afterNoteCreated`) and
//! `Webkul\Admin\Listeners\Customer::afterCreated`.

use laravel::event::{Event, listener};
use laravel::mail;

use super::mail::NoteNotification;
use super::mail::customer::{
    EmailVerificationNotification, RegistrationNotification, SubscriptionNotification, UpdatePasswordNotification,
};
use crate::admin::mail::customer::RegistrationNotification as AdminRegistrationNotification;
use crate::customer::events::{CustomerCreated, CustomerPasswordUpdated, CustomerRegistered, CustomerSubscribed};
use crate::events::CustomerNoteCreated;
use crate::models::customer::CustomerNote;
use crate::support::core::{self, config::is_truthy};

/// `core()->getConfigData($field)` as a flag.
async fn config_flag(field: &str) -> laravel::Result<bool> {
    Ok(is_truthy(&core::load().await?.config_data(field)))
}

/// `customer.registration.after` → `Shop\Listeners\Customer::afterCreated`: the verification
/// email while verification is on, else the welcome email when the store sends it.
#[listener]
pub async fn send_registration_emails(event: Event<CustomerRegistered>) -> laravel::Result<()> {
    let customer = event.customer.clone();

    if config_flag("customer.settings.email.verification").await? {
        if let Err(error) = mail::queue(EmailVerificationNotification { customer }).await {
            tracing::info!("EmailVerificationNotification Error");
            laravel::report(error);
        }

        return Ok(());
    }

    if !config_flag("emails.general.notifications.emails.general.notifications.registration").await? {
        return Ok(());
    }

    if let Err(error) = mail::queue(RegistrationNotification { customer }).await {
        laravel::report(error);
    }

    Ok(())
}

/// `customer.password.update.after` → `Shop\Listeners\Customer::afterPasswordUpdated`.
#[listener]
pub async fn send_password_updated_email(event: Event<CustomerPasswordUpdated>) -> laravel::Result<()> {
    if let Err(error) = mail::queue(UpdatePasswordNotification {
        customer: event.customer.clone(),
    })
    .await
    {
        laravel::report(error);
    }

    Ok(())
}

/// `customer.create.after` → `Admin\Listeners\Customer::afterCreated`: tells the admin, when the
/// store is set to.
#[listener]
pub async fn notify_admin_of_new_customer(event: Event<CustomerCreated>) -> laravel::Result<()> {
    let field =
        "emails.general.notifications.emails.general.notifications.customer_registration_confirmation_mail_to_admin";

    if !config_flag(field).await? {
        return Ok(());
    }

    if let Err(error) = mail::queue(AdminRegistrationNotification {
        customer: event.customer.clone(),
    })
    .await
    {
        laravel::report(error);
    }

    Ok(())
}

/// `customer.subscription.after` → `Shop\Listeners\Customer::afterSubscribed`: confirms the
/// subscription to the subscriber.
#[listener]
pub async fn send_subscription_email(event: Event<CustomerSubscribed>) -> laravel::Result<()> {
    if let Err(error) = mail::queue(SubscriptionNotification {
        subscribers_list: event.subscription.clone(),
    })
    .await
    {
        laravel::report(error);
    }

    Ok(())
}

/// `customer.note.create.after` → `Customer::afterNoteCreated`. Bagisto flashes a failure to
/// queue as a warning; the listener has no session here, so it is logged.
#[listener]
pub async fn mail_customer_note(event: Event<CustomerNoteCreated>) -> laravel::Result<()> {
    if !event.note.customer_notified {
        return Ok(());
    }

    let mut note = CustomerNote::find_or_fail(event.note.id).await?;
    note.load(CustomerNote::customer).await?;

    if let Err(error) = mail::queue(NoteNotification { customer_note: note }).await {
        tracing::warn!("{error}");
    }

    Ok(())
}
