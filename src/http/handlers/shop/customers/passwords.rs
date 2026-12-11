//! `Webkul\Shop\Http\Controllers\Customer\ForgotPasswordController` and
//! `ResetPasswordController`: the reset link and the new password.

use crate::support::views::composed as view;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use super::super::input;
use crate::customer::captcha::Captcha;
use crate::customer::events::CustomerPasswordUpdated;
use crate::customer::passwords::{self, Status};
use crate::events::{PasswordReset, PasswordResetUser};
use crate::http::validation::{validate, validate_with_messages};
use crate::support::core::{self, config::display};
use crate::support::routes;
use crate::support::translator::trans;

/// `core()->getCurrentChannel()->id`.
async fn channel_id() -> laravel::Result<u32> {
    core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"id\" on null"))
}

/// `shop.customers.forgot_password.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(view("shop.customers.forgot-password", ()).into_response())
}

/// `shop.customers.forgot_password.store`: the reset link for the channel's customer with the
/// address. The page answers the same whether or not one was sent.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();

    let captcha = Captcha::new();
    let rules = captcha.validations([("email".to_owned(), "required|email".to_owned())].into());
    let rules: Vec<(&str, &str)> = rules
        .iter()
        .map(|(attribute, rule)| (attribute.as_str(), rule.as_str()))
        .collect();
    validate_with_messages(&input, &rules, &[]).await?;

    let sent = async { passwords::send_reset_link(&display(&input["email"]), channel_id().await?).await };

    let (key, message) = match sent.await {
        Ok(Status::ResetThrottled) => ("warning", "shop::app.customers.forgot-password.already-sent"),
        Ok(_) => ("success", "shop::app.customers.forgot-password.reset-link-sent"),
        Err(error) => {
            laravel::report(error);
            ("error", "shop::app.customers.forgot-password.reset-link-failed")
        }
    };

    session.flash(key, trans(message, &[]));

    Ok(routes::redirect("shop.customers.forgot_password.create")?.into_response())
}

/// `shop.customers.reset_password.create`.
pub async fn reset_create(Params(token): Params<String>) -> laravel::Result<Response> {
    let email = input()["email"].clone();

    Ok(view(
        "shop.customers.reset-password",
        json!({ "token": token, "email": email }),
    )
    .into_response())
}

/// `shop.customers.reset_password.store`: the new password, for the customer of the channel the
/// token was issued to.
pub async fn reset_store(session: Session, request: Request) -> laravel::Result<Response> {
    let input = input();

    let email = display(&input["email"]);
    let session_id = session.id();

    // PHP's `try` takes in the validation too: a refused form comes back with a flash.
    let reset = async {
        validate(
            &input,
            &[
                ("token", "required"),
                ("email", "required|email"),
                ("password", "required|confirmed|min:6"),
            ],
        )
        .await?;

        let channel_id = channel_id().await?;
        let status = passwords::reset(
            &email,
            channel_id,
            &display(&input["token"]),
            &display(&input["password"]),
            Some(&session_id),
        )
        .await?;

        if status == Status::PasswordReset {
            let customer = passwords::customer_of(&email, channel_id).await?;

            if let Some(customer) = customer {
                PasswordReset {
                    user: PasswordResetUser::Customer(customer.clone()),
                }
                .dispatch()
                .await?;

                CustomerPasswordUpdated { customer }.dispatch().await?;
            }
        }

        laravel::Result::<Status>::Ok(status)
    };

    match reset.await {
        Ok(Status::PasswordReset) => Ok(routes::redirect("shop.customers.account.profile.index")?.into_response()),
        Ok(status) => {
            let mut errors = InvalidInput::new();
            errors.add("email", trans(status.key(), &[]));

            Ok(Redirect::back()
                .with_input(&request)
                .with_errors(errors)
                .into_response())
        }
        Err(error) => {
            session.flash("error", trans(&error.to_string(), &[]));

            Ok(Redirect::back().into_response())
        }
    }
}
