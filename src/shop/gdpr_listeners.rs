//! Port of `Webkul\Shop\Listeners\GDPR`: the customer's emails about their data requests.

use laravel::event::{Event, listener};
use laravel::mail;

use super::mail::gdpr::{NewRequestNotification, StatusUpdateNotification, gdpr_request_data};
use crate::customer::events::{GdprRequestCreated, GdprRequestUpdated};
use crate::support::translator::trans;

/// `customer.account.gdpr-request.create.after` → `afterGdprRequestCreated`.
#[listener]
pub async fn send_gdpr_request_created_email(event: Event<GdprRequestCreated>) -> laravel::Result<()> {
    let notification = NewRequestNotification {
        email: event.request.email.clone(),
        gdpr_request: gdpr_request_data(&event.request).await?,
    };

    match mail::queue(notification).await {
        Ok(_) => event
            .session
            .flash("success", trans("shop::app.customers.account.gdpr.success-verify", &[])),
        Err(_) => event.session.flash(
            "warning",
            trans("shop::app.customers.account.gdpr.success-verify-email-unsent", &[]),
        ),
    }

    Ok(())
}

/// `customer.account.gdpr-request.update.after` → `afterGdprRequestUpdated`.
#[listener]
pub async fn send_gdpr_request_updated_email(event: Event<GdprRequestUpdated>) -> laravel::Result<()> {
    let notification = StatusUpdateNotification {
        email: event.request.email.clone(),
        gdpr_request: gdpr_request_data(&event.request).await?,
    };

    if let Err(error) = mail::queue(notification).await {
        laravel::report(error);
    }

    Ok(())
}
