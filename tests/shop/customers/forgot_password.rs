//! Port of `packages/Webkul/Shop/tests/Feature/Customers/ForgotPasswordTest.php`.

use app::models::customer::Customer;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::route;
use crate::support::shop::Shopper;

/// `brokerRefusingToSend('customers')`: the password broker fails the way an unreachable mail
/// server does. PHP mocks the broker to throw the SMTP transport's connection error; here the
/// application's mailer points at a mail server that is not listening, so sending the reset link
/// fails with that same connection error.
fn broker_refusing_to_send() -> Application {
    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", "2525"),
        ])
        .create()
}

// A Mail Server That Cannot Be Reached

#[laravel::test(app = broker_refusing_to_send)]
async fn should_not_show_the_visitor_what_the_mail_server_said_when_it_cannot_be_reached(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let response = shopper
        .send(
            shopper
                .post(route("shop.customers.forgot_password.store"))
                .form(json!({ "email": customer.email })),
        )
        .await;
    response.assert_redirect_to(route("shop.customers.forgot_password.create"));

    let error = response
        .session("error")
        .and_then(|error| error.as_str())
        .unwrap_or_default()
        .to_owned();

    assert_eq!(
        error,
        trans("shop::app.customers.forgot-password.reset-link-failed", &[])
    );
    assert!(!error.contains("2525"));
    assert!(!error.contains("127.0.0.1"));
    Ok(())
}
