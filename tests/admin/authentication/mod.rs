use laravel::Application;
use laravel::config::mail::MailerConfig;
use laravel::mail::{Email, SentMessage, Transport};

mod account_avatar_seo;
mod forgot_password;
mod login;
mod two_factor_authentication;

/// A mail server that refuses every email with this error, the `andThrow` of the PHP tests that
/// mock the mailer or the password broker.
struct UnreachableMailServer {
    error: &'static str,
}

impl Transport for UnreachableMailServer {
    async fn send(&self, _email: &Email) -> laravel::Result<SentMessage> {
        Err(laravel::Error::msg(self.error))
    }
}

/// An application whose default mailer fails every send with this error.
fn app_with_unreachable_mail_server(error: &'static str) -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config
                .mail
                .add_mailer("unreachable", MailerConfig::custom("unreachable"));
            config.mail.default = "unreachable".into();
        })
        .with_services(move |app| {
            app.mail().extend("unreachable", move |_app, _definition| async move {
                Ok(UnreachableMailServer { error })
            });
        })
        .create()
}

/// `Password::shouldReceive('broker')->with('admins')` throwing on `sendResetLink`: the mail server
/// behind the broker cannot be reached.
pub(crate) fn app_with_connection_refused_mail_server() -> Application {
    app_with_unreachable_mail_server(
        "Connection could not be established with host \"127.0.0.1:2525 (Connection refused)",
    )
}

/// `Mail::shouldReceive('to->send')->andThrow(new Exception('Mail server error'))`.
pub(crate) fn app_with_failing_mail_server() -> Application {
    app_with_unreachable_mail_server("Mail server error")
}
