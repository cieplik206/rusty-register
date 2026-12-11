//! Port of `Webkul\Shop\Mail\Customer\GDPR\{NewRequestNotification, StatusUpdateNotification}`:
//! the customer's copy of a data request, filed or changed.

use laravel::mail::{Address, Mailable, Message};
use laravel::view::{data, view};
use serde_json::Value;

use super::customer::customer_view_data;
use super::sender;
use crate::models::customer::Customer;
use crate::models::gdpr::GDPRDataRequest;
use crate::support::translator::trans;
use crate::support::views::view_name;

/// The request as the emails read it: its columns and its `customer`.
pub async fn gdpr_request_data(request: &GDPRDataRequest) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(request)?;

    data["customer"] = match Customer::find(request.customer_id).await? {
        Some(customer) => customer_view_data(&customer)?,
        None => Value::Null,
    };

    Ok(data)
}

/// `NewRequestNotification`.
pub struct NewRequestNotification {
    pub email: String,
    pub gdpr_request: Value,
}

impl Mailable for NewRequestNotification {
    fn build(&self) -> laravel::Result<Message> {
        let subject = if self.gdpr_request["type"] == "update" {
            "shop::app.emails.customers.gdpr.new-update-request"
        } else {
            "shop::app.emails.customers.gdpr.new-delete-request"
        };

        Ok(sender(Message::new())
            .to(Address::new(self.email.clone()))
            .subject(trans(subject, &[]))
            .view(view(
                view_name("shop::emails.customers.gdpr.new-request"),
                data! { gdprRequest => self.gdpr_request.clone() },
            )))
    }
}

/// `StatusUpdateNotification`.
pub struct StatusUpdateNotification {
    pub email: String,
    pub gdpr_request: Value,
}

impl Mailable for StatusUpdateNotification {
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(self.email.clone()))
            .subject(trans("shop::app.emails.customers.gdpr.status-update.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.gdpr.status-update-notification"),
                data! { gdprRequest => self.gdpr_request.clone() },
            )))
    }
}
