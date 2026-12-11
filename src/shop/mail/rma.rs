//! Port of `Webkul\Shop\Mail\Customer\RMA` (`CustomerRMARequestNotification`,
//! `CustomerRMAStatusNotification`, `AdminToCustomerConversationNotification`) and of
//! `Webkul\Admin\Mail\Admin\RMA\CustomerToAdminConversationNotification`, which the storefront's
//! and the admin's RMA pages send.

use laravel::mail::{Address, Mailable, Message};
use laravel::view::{data, view};
use serde_json::Value;

use crate::models::customer::Customer;
use crate::models::rma::RMA;
use crate::models::sales::Order;
use crate::support::core::{self, config::display};
use crate::support::translator::trans;
use crate::support::views::view_name;

/// `$rma->order->customer`'s email and name.
pub async fn order_customer(rma: &RMA) -> laravel::Result<Option<(String, String)>> {
    let Some(order) = Order::find(rma.order_id).await? else {
        return Ok(None);
    };

    let Some(customer_id) = order.customer_id else {
        return Ok(None);
    };

    Ok(Customer::find(customer_id).await?.map(|customer| {
        (
            customer.email.clone().unwrap_or_default(),
            format!("{} {}", customer.first_name, customer.last_name),
        )
    }))
}

/// `CustomerRMARequestNotification`: the customer's copy of the request, from the store admin.
pub struct CustomerRMARequestNotification {
    /// `$this->rma->order->customer`'s email and name.
    pub customer: (String, String),
    /// The request as the view reads it.
    pub rma: Value,
}

impl Mailable for CustomerRMARequestNotification {
    fn build(&self) -> laravel::Result<Message> {
        let message = match core::try_current() {
            Some(core) => {
                let admin = core.admin_email_details();

                Message::new().from(Address::new(admin.email).with_name(admin.name))
            }
            None => Message::new(),
        };

        Ok(message
            .to(Address::new(self.customer.0.clone()).with_name(self.customer.1.clone()))
            .subject(trans("shop::app.rma.customer.create.heading", &[]))
            .view(view(
                view_name("shop::emails.customers.rma.new-rma-request"),
                data! { rma => self.rma.clone() },
            )))
    }
}

/// `CustomerToAdminConversationNotification`: a customer's message on a request, to the store
/// admin.
pub struct CustomerToAdminConversationNotification {
    /// `$this->rmaMessage->rma->order->customer`'s email and name.
    pub customer: (String, String),
    /// The message as the view reads it.
    pub rma_message: Value,
}

impl Mailable for CustomerToAdminConversationNotification {
    fn build(&self) -> laravel::Result<Message> {
        let configured = |field: &str| {
            core::try_current()
                .map(|core| display(&core.config_data(field)))
                .filter(|value| !value.is_empty() && value != "0")
        };

        // `config('mail.admin')`: `env('ADMIN_MAIL_ADDRESS')` and `env('ADMIN_MAIL_NAME', 'Admin')`.
        let admin_email = configured("emails.configure.email_settings.admin_email")
            .unwrap_or_else(|| std::env::var("ADMIN_MAIL_ADDRESS").unwrap_or_default());
        let admin_name = configured("emails.configure.email_settings.admin_name")
            .unwrap_or_else(|| std::env::var("ADMIN_MAIL_NAME").unwrap_or_else(|_| "Admin".to_owned()));

        Ok(Message::new()
            .from(Address::new(self.customer.0.clone()).with_name(self.customer.1.clone()))
            .to(Address::new(admin_email).with_name(admin_name))
            .subject(trans("admin::app.emails.rma.conversation.subject", &[]))
            .view(view(
                view_name("admin::emails.rma.conversation.message"),
                data! { rmaMessage => self.rma_message.clone() },
            )))
    }
}

/// `CustomerRMAStatusNotification`: the customer learns their request changed status.
pub struct CustomerRMAStatusNotification {
    /// `$this->rma->order->customer`'s email and name.
    pub customer: (String, String),
    /// The request as the view reads it: its `id`, `status` and `order.customer.name`.
    pub rma: Value,
}

impl Mailable for CustomerRMAStatusNotification {
    fn build(&self) -> laravel::Result<Message> {
        Ok(super::sender(Message::new())
            .to(Address::new(self.customer.0.clone()).with_name(self.customer.1.clone()))
            .subject(trans("shop::app.rma.mail.status.title", &[]))
            .view(view(
                view_name("shop::emails.customers.rma.status"),
                data! { rma => self.rma.clone() },
            )))
    }
}

/// `AdminToCustomerConversationNotification`: the store admin's message on a request, to the
/// customer.
pub struct AdminToCustomerConversationNotification {
    /// `$this->rmaMessage->rma->order->customer`'s email and name.
    pub customer: (String, String),
    /// The message as the view reads it, with its `rma.order.customer.name`.
    pub rma_message: Value,
}

impl Mailable for AdminToCustomerConversationNotification {
    fn build(&self) -> laravel::Result<Message> {
        Ok(super::sender(Message::new())
            .to(Address::new(self.customer.0.clone()).with_name(self.customer.1.clone()))
            .subject(trans("shop::app.rma.mail.customer-conversation.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.rma.conversation.message"),
                data! { rmaMessage => self.rma_message.clone() },
            )))
    }
}
