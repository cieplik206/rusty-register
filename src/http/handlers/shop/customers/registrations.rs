//! `Webkul\Shop\Http\Controllers\Customer\RegistrationController`: signing up, verifying the
//! email address and resending the verification email.

use crate::support::views::composed as view;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::Value;

use super::super::input;
use crate::customer::captcha::Captcha;
use crate::customer::events::{CustomerCreated, CustomerRegistered};
use crate::http::validation::validate_with_messages;
use crate::models::core::SubscribersList;
use crate::models::customer::{Customer, CustomerGroup};
use crate::product::data::is_empty;
use crate::shop::mail::customer::{EmailVerificationNotification, RegistrationNotification};
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;

/// `shop.customers.register.index`.
pub async fn index() -> laravel::Result<Response> {
    Ok(view("shop.customers.sign-up", ()).into_response())
}

/// `RegistrationRequest`: names, an email address not yet signed up on the channel, a confirmed
/// password of six characters, and the captcha while it is on.
async fn validate_registration(input: &Value, channel_id: u32) -> laravel::Result<()> {
    let captcha = Captcha::new();
    let unique_email = format!("email|required|max:255|unique:customers,email,NULL,id,channel_id,{channel_id}");
    let rules = captcha.validations(
        [
            ("first_name".to_owned(), "string|required|max:255".to_owned()),
            ("last_name".to_owned(), "string|required|max:255".to_owned()),
            ("email".to_owned(), unique_email),
            ("password".to_owned(), "confirmed|min:6|required".to_owned()),
        ]
        .into(),
    );
    let messages = captcha.validation_messages(Default::default());

    let rules: Vec<(&str, &str)> = rules
        .iter()
        .map(|(attribute, rule)| (attribute.as_str(), rule.as_str()))
        .collect();
    let messages: Vec<(&str, String)> = messages
        .iter()
        .map(|(key, message)| (key.as_str(), message.clone()))
        .collect();

    validate_with_messages(input, &rules, &messages).await
}

/// `shop.customers.register.store`.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();
    let core = core::load().await?;
    let channel_id = core
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"id\" on null"))?;

    validate_registration(&input, channel_id).await?;

    let group_code = display(&core.config_data("customer.settings.create_new_account_options.default_group"));
    let verification = is_truthy(&core.config_data("customer.settings.email.verification"));

    let subscription = SubscribersList::query()
        .filter(SubscribersList::email.eq(display(&input["email"])))
        .first()
        .await?;

    let group = CustomerGroup::query()
        .filter(CustomerGroup::code.eq(group_code))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"id\" on null"))?;

    let is_subscribed = input.get("is_subscribed").filter(|value| !value.is_null());
    let subscribed_to_news_letter = match is_subscribed {
        Some(value) => is_truthy(value),
        None => subscription
            .as_ref()
            .is_some_and(|subscription| subscription.is_subscribed),
    };

    let password = laravel::hash::make(display(&input["password"])).await?.into_string();

    let customer = create!(Customer {
        first_name: display(&input["first_name"]),
        last_name: display(&input["last_name"]),
        email: Some(display(&input["email"])),
        password: Some(password),
        api_token: Some(laravel::str::random(80)),
        is_verified: !verification,
        customer_group_id: Some(group.id),
        channel_id: Some(channel_id),
        token: Some(laravel::str::random(64)),
        subscribed_to_news_letter: subscribed_to_news_letter,
    })
    .await?;

    if let Some(subscription) = &subscription {
        let mut subscription = subscription.clone();
        update!(subscription {
            customer_id: Some(customer.id),
        })
        .await?;
    }

    if is_subscribed.is_some_and(|value| !is_empty(value)) && subscription.is_none() {
        create!(SubscribersList {
            email: display(&input["email"]),
            customer_id: Some(customer.id),
            channel_id: channel_id,
            is_subscribed: true,
            token: Some(laravel::str::random(64)),
        })
        .await?;
    }

    CustomerCreated {
        customer: customer.clone(),
    }
    .dispatch()
    .await?;
    CustomerRegistered { customer }.dispatch().await?;

    let message = if verification {
        "shop::app.customers.signup-form.success-verify"
    } else {
        "shop::app.customers.signup-form.success"
    };
    session.flash("success", trans(message, &[]));

    Ok(routes::redirect("shop.customer.session.index")?.into_response())
}

/// `shop.customers.verify`: the customer whose token it is verified, and welcomed when the store
/// sends the welcome email.
pub async fn verify_account(session: Session, Params(token): Params<String>) -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?.id;
    let customer = laravel::db::transaction(async |_| {
        let customer = Customer::query()
            .filter(Customer::token.eq(Some(token.clone())))
            .filter(Customer::channel_id.eq(Some(channel)) | Customer::channel_id.is_null())
            .lock_for_update()
            .first()
            .await?;
        let Some(mut customer) = customer else {
            return Ok(None);
        };
        update!(customer {
            is_verified: true,
            token: None
        })
        .await?;
        Ok(Some(customer))
    })
    .await?;

    match customer {
        Some(customer) => {
            if is_truthy(&core.config_data("emails.general.notifications.emails.general.notifications.registration")) {
                mail::queue(RegistrationNotification {
                    customer: customer.clone(),
                })
                .await?;
            }

            session.flash("success", trans("shop::app.customers.signup-form.verified", &[]));
        }
        None => {
            session.flash("warning", trans("shop::app.customers.signup-form.verify-failed", &[]));
        }
    }

    Ok(routes::redirect("shop.customer.session.index")?.into_response())
}

/// `shop.customers.resend.verification_email`: a new token, and the verification email again.
pub async fn resend_verification_email(
    session: Session,
    Params(email): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let customer = Customer::query()
        .filter(Customer::email.eq(Some(email)))
        .first()
        .await?;

    let Some(mut customer) = customer else {
        session.flash(
            "success",
            trans("shop::app.customers.signup-form.verification-sent", &[]),
        );

        return Ok(Redirect::back().into_response());
    };

    update!(customer {
        token: Some(laravel::str::random(64)),
    })
    .await?;

    if let Err(error) = mail::queue(EmailVerificationNotification { customer }).await {
        laravel::report(error);
        session.flash(
            "error",
            trans("shop::app.customers.signup-form.verification-not-sent", &[]),
        );

        return Ok(Redirect::back().into_response());
    }

    session.flash(
        "success",
        trans("shop::app.customers.signup-form.verification-sent", &[]),
    );

    let mut response = Redirect::back().into_response();
    for cookie in ["enable-resend", "email-for-resend"] {
        if request.cookie(cookie).is_some() {
            response = response.without_cookie(cookie);
        }
    }

    Ok(response)
}
