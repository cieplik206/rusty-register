//! Port of `packages/Webkul/SocialLogin/src/Http/Controllers/LoginController.php`: signing
//! customers in through the providers the store enabled.

use laravel::prelude::*;

use crate::http::auth::customer as auth;
use crate::http::cart;
use crate::http::handlers::shop::input;
use crate::http::middleware::shop::sign_in_for_request;
use crate::social_login::{PROVIDERS, Socialite, find_or_create_customer};
use crate::support::core::{self, config};
use crate::support::routes;
use crate::support::translator::trans;

/// `customer.social_login.index`: `LoginController::redirectToProvider`.
pub async fn index(
    socialite: Inject<Socialite>,
    session: Session,
    Params(provider): Params<String>,
) -> laravel::Result<Response> {
    abort_unless_enabled(&provider).await?;

    match socialite.redirect(&provider, &session).await {
        Ok(url) => Ok(Redirect::to(url).into_response()),
        Err(error) => {
            session.flash("error", error.to_string());

            Ok(routes::redirect("shop.customer.session.index")?.into_response())
        }
    }
}

/// `customer.social_login.callback`: `LoginController::handleProviderCallback`.
pub async fn callback(
    socialite: Inject<Socialite>,
    session: Session,
    Params(provider): Params<String>,
) -> laravel::Result<Response> {
    abort_unless_enabled(&provider).await?;

    let Ok(user) = socialite.user(&provider, &session, &input()).await else {
        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    };

    let Some(customer) = find_or_create_customer(&user, &provider).await? else {
        session.flash(
            "error",
            trans("shop::app.customers.login-form.social-account-exists", &[]),
        );

        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    };

    if customer.status == 0 {
        session.flash("warning", trans("shop::app.customers.login-form.not-activated", &[]));

        return Ok(routes::redirect("shop.customer.session.index")?.into_response());
    }

    auth::login(&session, &customer)?;

    // `customer.after.login`: `CustomerEventsHandler::onCustomerLogin` merges the guest cart.
    sign_in_for_request(Some(customer.clone())).await;
    cart::cart().await.merge_cart(&customer).await?;
    cart::reset_for(&session, Some(customer)).await;

    if let Some(intended) = session.pull::<String>("shop.url.intended") {
        return Ok(Redirect::to(intended).into_response());
    }

    Ok(routes::redirect("shop.customers.account.profile.index")?.into_response())
}

/// Port of `LoginController::abortUnlessEnabled`: a 404 for an unknown provider or one the
/// store hasn't enabled.
async fn abort_unless_enabled(provider: &str) -> laravel::Result<()> {
    let Some((_, field)) = PROVIDERS.iter().find(|(name, _)| *name == provider) else {
        return Err(laravel::abort(404));
    };

    let core = core::load().await?;

    if !config::is_truthy(&core.config_data(&format!("customer.settings.social_login.{field}"))) {
        return Err(laravel::abort(404));
    }

    Ok(())
}
