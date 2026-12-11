//! `Webkul\Core\Core`'s email sender settings.

use laravel::config::mail::Mail;

use super::Core;
use super::config::display;

/// `['name' => .., 'email' => ..]`, as `getSenderEmailDetails()` gives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SenderEmailDetails {
    pub name: String,
    pub email: String,
}

impl Core {
    /// `getSenderEmailDetails()`: the sender name and address configured for the store's email,
    /// else the mailer's `from`.
    pub fn sender_email_details(&self) -> SenderEmailDetails {
        let from = laravel::config().section::<Mail>().from.clone();

        let configured =
            |field: &str| Some(display(&self.config_data(field))).filter(|value| !value.is_empty() && value != "0");

        SenderEmailDetails {
            name: configured("emails.configure.email_settings.sender_name")
                .unwrap_or_else(|| from.name().unwrap_or_default().to_owned()),
            email: configured("emails.configure.email_settings.sender_email")
                .unwrap_or_else(|| from.email().to_owned()),
        }
    }

    /// `getContactEmailDetails()`: the contact name and address configured for the store's
    /// email, else `mail.contact`, else the mailer's `from`.
    pub fn contact_email_details(&self) -> SenderEmailDetails {
        let from = laravel::config().section::<Mail>().from.clone();

        let configured =
            |field: &str| Some(display(&self.config_data(field))).filter(|value| !value.is_empty() && value != "0");
        let env = |key: &str| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.is_empty() && value != "0")
        };

        SenderEmailDetails {
            name: configured("emails.configure.email_settings.contact_name")
                .or_else(|| match std::env::var("CONTACT_MAIL_NAME") {
                    Ok(name) => Some(name).filter(|name| !name.is_empty() && name != "0"),
                    Err(_) => Some("Contact".to_owned()),
                })
                .unwrap_or_else(|| from.name().unwrap_or_default().to_owned()),
            email: configured("emails.configure.email_settings.contact_email")
                .or_else(|| env("CONTACT_MAIL_ADDRESS"))
                .unwrap_or_else(|| from.email().to_owned()),
        }
    }

    /// `getAdminEmailDetails()`: the admin name and address configured for the store's email,
    /// else `mail.admin`, else the mailer's `from`.
    pub fn admin_email_details(&self) -> SenderEmailDetails {
        let from = laravel::config().section::<Mail>().from.clone();

        let configured =
            |field: &str| Some(display(&self.config_data(field))).filter(|value| !value.is_empty() && value != "0");
        let env = |key: &str| {
            std::env::var(key)
                .ok()
                .filter(|value| !value.is_empty() && value != "0")
        };

        SenderEmailDetails {
            name: configured("emails.configure.email_settings.admin_name")
                .or_else(|| match std::env::var("ADMIN_MAIL_NAME") {
                    Ok(name) => Some(name).filter(|name| !name.is_empty() && name != "0"),
                    Err(_) => Some("Admin".to_owned()),
                })
                .unwrap_or_else(|| from.name().unwrap_or_default().to_owned()),
            email: configured("emails.configure.email_settings.admin_email")
                .or_else(|| env("ADMIN_MAIL_ADDRESS"))
                .unwrap_or_else(|| from.email().to_owned()),
        }
    }
}
