//! The admin panel's own email: `Webkul\Admin\Mail\Admin`.

use laravel::mail::{Address, Mailable, Message};
use laravel::notification;
use laravel::view::{data, view};

use crate::models::customer::Customer;
use crate::models::user::Admin;
use crate::support::translator::trans;
use crate::support::views::view_name;

use super::sender;

/// Port of `Webkul\Admin\Mail\Customer\NewCustomerNotification`: the sign in details of a customer
/// an admin created, with the password generated for them.
pub struct NewCustomerNotification {
    pub customer: Customer,
    pub password: String,
}

impl Mailable for NewCustomerNotification {
    /// `envelope()` and `content()`: to the customer, from the store's sender.
    fn build(&self) -> laravel::Result<Message> {
        let mut customer = serde_json::to_value(&self.customer)?;
        customer["name"] = format!("{} {}", self.customer.first_name, self.customer.last_name).into();

        Ok(crate::shop::mail::sender(Message::new())
            .to(self.customer.email.clone().unwrap_or_default())
            .subject(trans("shop::app.emails.customers.registration.subject", &[]))
            .view(view(
                view_name("shop::emails.customers.new-customer"),
                data! {
                    customer => customer,
                    password => self.password,
                },
            )))
    }
}

/// Port of `Webkul\Admin\Mail\Admin\ResetPasswordNotification`: the link that resets an admin's
/// password, sent by the `admins` password broker.
pub struct ResetPasswordNotification {
    pub token: String,
}

#[notification]
impl ResetPasswordNotification {
    fn mail(&self, admin: &Admin) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .subject(trans("admin::app.emails.admin.forgot-password.subject", &[]))
            .view(view(
                view_name("admin::emails.admin.forget-password"),
                data! { userName => admin.name, token => self.token },
            )))
    }
}

/// Port of `Webkul\Admin\Mail\Admin\BackupCodesNotification`: the plain backup codes of an admin
/// who just turned two factor authentication on (only their hashes are stored).
pub struct BackupCodesNotification {
    pub admin: Admin,
    pub backup_codes: Vec<String>,
}

impl Mailable for BackupCodesNotification {
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(Address::new(&self.admin.email))
            .subject(trans("admin::app.account.emails.backup-codes.subject", &[]))
            .view(view(
                view_name("admin::emails.admin.backup-codes"),
                data! { admin => self.admin, backupCodes => self.backup_codes },
            )))
    }
}
