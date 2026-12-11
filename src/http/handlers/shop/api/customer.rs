//! `Webkul\Shop\Http\Controllers\API\CustomerController`: signing in from the storefront's
//! scripts.

use laravel::prelude::*;
use serde_json::json;

use super::super::{input, json};
use crate::http::handlers::shop::customers::sessions::{SignIn, resend_cookies, sign_in, validate_login};
use crate::support::core::config::display;
use crate::support::translator::trans;

/// `shop.api.customers.session.create`.
pub async fn login(session: Session, request: Request) -> laravel::Result<Response> {
    let input = input();

    validate_login(&input).await?;

    let ip = request.ip().to_string();

    Ok(match sign_in(&session, &input, &ip).await? {
        SignIn::TooManyAttempts(too_many) => {
            let message = too_many;

            json(
                StatusCode::TOO_MANY_REQUESTS,
                json!({ "message": message, "errors": { "email": [message] } }),
            )
        }
        SignIn::InvalidCredentials => forbidden("shop::app.customers.login-form.invalid-credentials"),
        SignIn::NotActivated => forbidden("shop::app.customers.login-form.not-activated"),
        SignIn::NotVerified => resend_cookies(
            forbidden("shop::app.customers.login-form.verify-first"),
            &display(&input["email"]),
        ),
        SignIn::SignedIn(_) => json(StatusCode::OK, json!([])),
    })
}

fn forbidden(message: &str) -> Response {
    json(StatusCode::FORBIDDEN, json!({ "message": trans(message, &[]) }))
}
