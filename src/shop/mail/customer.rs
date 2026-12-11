//! Port of `packages/Webkul/Shop/src/Mail/Customer`: the emails a storefront customer receives.

use laravel::mail::{Address, Mailable, Message};
use laravel::view::{data, view};

use crate::models::core::SubscribersList;
use crate::models::customer::{Customer, CustomerNote};
use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::Invoice;
use crate::support::translator::trans;
use crate::support::views::{view_name, withdrawal_data};

use super::sender;
use laravel::notification;

/// Port of `Webkul\Shop\Mail\Customer\SubscriptionNotification`: confirms a newsletter
/// subscription to the subscriber.
pub struct SubscriptionNotification {
    pub subscribers_list: SubscribersList,
}

impl Mailable for SubscriptionNotification {
    /// `envelope()` and `content()`: to the subscriber, greeted by `fullName`, which the
    /// subscription's missing `first_name` and `last_name` leave empty.
    fn build(&self) -> laravel::Result<Message> {
        let mut subscribers_list = serde_json::to_value(&self.subscribers_list)?;
        subscribers_list["token"] = serde_json::json!(self.subscribers_list.token);

        Ok(sender(Message::new())
            .to(Address::new(self.subscribers_list.email.clone()))
            .subject(trans("shop::app.emails.customers.subscribed.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.subscribed"),
                data! { subscribersList => subscribers_list, fullName => "" },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\EmailVerificationNotification`: asks a newly registered
/// customer to verify their email address.
pub struct EmailVerificationNotification {
    pub customer: Customer,
}

impl Mailable for EmailVerificationNotification {
    /// `envelope()` and `content()`: the verification link, to the customer's address.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(self.customer.email.clone().unwrap_or_default()))
            .subject(trans("shop::app.emails.customers.verification.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.email-verification"),
                data! { customer => customer_view_data(&self.customer)? },
            )))
    }
}

/// The customer as a mail's view reads the model: with its `name` accessor and the `token`
/// attribute, which the model doesn't hide.
pub fn customer_view_data(customer: &Customer) -> laravel::Result<serde_json::Value> {
    let mut data = serde_json::to_value(customer)?;
    data["name"] = customer_name(customer).into();
    data["token"] = serde_json::json!(customer.token);

    Ok(data)
}

/// `Customer::getNameAttribute()`.
pub fn customer_name(customer: &Customer) -> String {
    format!(
        "{} {}",
        crate::support::php::ucfirst(&customer.first_name),
        crate::support::php::ucfirst(&customer.last_name)
    )
}

/// Port of `Webkul\Shop\Mail\Customer\RegistrationNotification`: welcomes a newly registered
/// customer.
pub struct RegistrationNotification {
    pub customer: Customer,
}

impl Mailable for RegistrationNotification {
    /// `envelope()` and `content()`: to the customer's address.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(self.customer.email.clone().unwrap_or_default()))
            .subject(trans("shop::app.emails.customers.registration.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.registration"),
                data! { customer => customer_view_data(&self.customer)? },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\UpdatePasswordNotification`: tells the customer their
/// password changed.
pub struct UpdatePasswordNotification {
    pub customer: Customer,
}

impl Mailable for UpdatePasswordNotification {
    /// `envelope()` and `content()`: to the customer, by name.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(self.customer.email.clone().unwrap_or_default()).with_name(customer_name(&self.customer)))
            .subject(trans("shop::app.emails.customers.update-password.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.update-password"),
                data! { customer => customer_view_data(&self.customer)? },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\ResetPasswordNotification`: the password reset link sent to
/// a customer, carrying the reset token.
pub struct ResetPasswordNotification {
    pub token: String,
}

#[notification]
impl ResetPasswordNotification {
    /// `toMail($notifiable)`: from the store's sender, with the reset link for the token.
    fn mail(&self, customer: &Customer) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .subject(trans("shop::app.emails.customers.forgot-password.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.forgot-password"),
                data! {
                    userName => customer_name(customer),
                    token => self.token,
                },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\NoteNotification`: a note an admin left on the customer's
/// account, sent to the customer.
pub struct NoteNotification {
    pub customer_note: CustomerNote,
}

impl Mailable for NoteNotification {
    /// `envelope()` and `content()`: to the note's customer, with the caller loading the note's
    /// `customer`.
    fn build(&self) -> laravel::Result<Message> {
        let customer = self
            .customer_note
            .customer
            .try_loaded()
            .and_then(Option::as_ref)
            .ok_or_else(|| laravel::Error::msg("The note's customer is not loaded."))?;

        let mut note = serde_json::to_value(&self.customer_note)?;
        note["customer"] = customer_view_data(customer)?;

        Ok(super::sender(Message::new())
            .to(customer.email.clone().unwrap_or_default())
            .subject(crate::support::translator::trans(
                "shop::app.emails.orders.commented.subject",
                &[],
            ))
            .view(laravel::view::view(
                crate::support::views::view_name("shop::emails.customers.commented"),
                laravel::view::data! { customerNote => note },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\InvoiceOverdueReminder`: reminds the customer who placed the
/// invoiced order that the invoice is overdue.
pub struct InvoiceOverdueReminder {
    pub invoice: Invoice,
}

impl Mailable for InvoiceOverdueReminder {
    /// `envelope()` and `content()`: addressed to the customer who placed the invoiced order,
    /// whose `order` relation the caller loads.
    fn build(&self) -> laravel::Result<Message> {
        let order = self
            .invoice
            .order
            .try_loaded()
            .and_then(Option::as_ref)
            .ok_or_else(|| laravel::Error::msg("The overdue invoice's order is not loaded."))?;

        let customer_full_name = order.customer_full_name();

        let mut invoice = serde_json::to_value(&self.invoice)?;
        let mut order_data = serde_json::to_value(order)?;
        order_data["customer_full_name"] = customer_full_name.clone().into();
        invoice["order"] = order_data;

        Ok(sender(Message::new())
            .to((order.customer_email.clone().unwrap_or_default(), customer_full_name))
            .subject(trans("shop::app.emails.customers.reminder.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.invoice-reminder"),
                data! { invoice => invoice },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\EUWithdrawal\GuestWithdrawalLink`: the signed link a guest
/// withdraws from an order through, queued to the order's email.
pub struct GuestWithdrawalLink {
    pub to_email: String,
    pub signed_url: String,
    pub order_increment_id: String,
}

impl Mailable for GuestWithdrawalLink {
    /// `envelope()` and `content()`: from the store's sender to the guest, with the link and the
    /// order number.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(&self.to_email))
            .subject(trans("shop::app.eu-withdrawal.emails.guest-link.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.eu-withdrawal.guest-link"),
                data! {
                    toEmail => self.to_email,
                    signedUrl => self.signed_url,
                    orderIncrementId => self.order_increment_id,
                },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Customer\EUWithdrawal\WithdrawalConfirmation`: the acknowledgement
/// of a received withdrawal on a durable medium.
pub struct WithdrawalConfirmation {
    pub withdrawal: Withdrawal,
}

impl WithdrawalConfirmation {
    /// The confirmation of `withdrawal`, with the order its subject names loaded.
    pub async fn new(withdrawal: &Withdrawal) -> laravel::Result<Self> {
        let mut withdrawal = withdrawal.clone();
        withdrawal.load(Withdrawal::order).await?;

        Ok(Self { withdrawal })
    }
}

impl Mailable for WithdrawalConfirmation {
    /// `envelope()` and `content()`: from the store's sender to the withdrawing customer, naming
    /// the order by its increment id when the caller loaded the `order` relation, else by its id.
    fn build(&self) -> laravel::Result<Message> {
        let order = self.withdrawal.order.try_loaded();
        let order_id = order.map_or_else(
            || self.withdrawal.order_id.to_string(),
            |order| order.increment_id.clone(),
        );

        let withdrawal = withdrawal_data::with_order(&self.withdrawal, order)?;

        Ok(sender(Message::new())
            .to(Address::new(&self.withdrawal.customer_email))
            .subject(trans(
                "shop::app.eu-withdrawal.emails.confirmation.subject",
                &[("order_id", order_id.as_str())],
            ))
            .view(view(
                view_name("shop::emails.customers.eu-withdrawal.confirmation"),
                data! { withdrawal => withdrawal },
            )))
    }
}
