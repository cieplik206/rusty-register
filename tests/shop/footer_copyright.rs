//! Port of `packages/Webkul/Shop/tests/Feature/FooterCopyrightTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::fpc;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::{route, route_with, set_config};

/// `pages carrying a copyright`: a storefront page that carries a copyright line, with the default
/// it falls back to.
fn page(name: &str) -> (String, &'static str) {
    match name {
        "home" => (
            route("shop.home.index"),
            "shop::app.components.layouts.footer.footer-text",
        ),
        "sign in" => (
            route("shop.customer.session.index"),
            "shop::app.customers.login-form.footer",
        ),
        "sign up" => (
            route("shop.customers.register.index"),
            "shop::app.customers.signup-form.footer",
        ),
        "forgot password" => (
            route("shop.customers.forgot_password.create"),
            "shop::app.customers.forgot-password.footer",
        ),
        "reset password" => (
            route_with("shop.customers.reset_password.create", vec!["a-token".into()]),
            "shop::app.customers.reset-password.footer",
        ),
        other => panic!("no page [{other}] carries a copyright"),
    }
}

/// `beforeEach`: the page cache switched off and emptied.
async fn without_page_cache() -> laravel::Result<()> {
    fpc::enable(false);
    fpc::clear().await
}

/// `trans($fallbackKey, ['current_year' => date('Y')])`.
fn fallback_copyright(fallback_key: &str) -> String {
    let year = app::support::php::now().strftime("%Y").to_string();
    trans(fallback_key, &[("current_year", &year)])
}

// Configured Copyright

async fn should_carry_the_configured_copyright(app: Application, page_name: &str) -> laravel::Result<()> {
    without_page_cache().await?;
    let (url, fallback_key) = page(page_name);

    set_config(&[(
        "general.content.footer.copyright_content",
        json!("Copyright QA Ltd. All rights reserved."),
    )])
    .await?;

    app.get(url)
        .await
        .assert_ok()
        .assert_see_html("Copyright QA Ltd. All rights reserved.")
        .assert_dont_see_html(&fallback_copyright(fallback_key));
    Ok(())
}

#[laravel::test]
async fn should_carry_the_configured_copyright__dataset_home(app: Application) -> laravel::Result<()> {
    should_carry_the_configured_copyright(app, "home").await
}

#[laravel::test]
async fn should_carry_the_configured_copyright__dataset_sign_in(app: Application) -> laravel::Result<()> {
    should_carry_the_configured_copyright(app, "sign in").await
}

#[laravel::test]
async fn should_carry_the_configured_copyright__dataset_sign_up(app: Application) -> laravel::Result<()> {
    should_carry_the_configured_copyright(app, "sign up").await
}

#[laravel::test]
async fn should_carry_the_configured_copyright__dataset_forgot_password(app: Application) -> laravel::Result<()> {
    should_carry_the_configured_copyright(app, "forgot password").await
}

#[laravel::test]
async fn should_carry_the_configured_copyright__dataset_reset_password(app: Application) -> laravel::Result<()> {
    should_carry_the_configured_copyright(app, "reset password").await
}

async fn should_fall_back_to_its_own_copyright_when_none_is_configured(
    app: Application,
    page_name: &str,
) -> laravel::Result<()> {
    without_page_cache().await?;
    let (url, fallback_key) = page(page_name);

    set_config(&[("general.content.footer.copyright_content", json!(""))]).await?;

    app.get(url)
        .await
        .assert_ok()
        .assert_see_html(&fallback_copyright(fallback_key));
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_its_own_copyright_when_none_is_configured__dataset_home(
    app: Application,
) -> laravel::Result<()> {
    should_fall_back_to_its_own_copyright_when_none_is_configured(app, "home").await
}

#[laravel::test]
async fn should_fall_back_to_its_own_copyright_when_none_is_configured__dataset_sign_in(
    app: Application,
) -> laravel::Result<()> {
    should_fall_back_to_its_own_copyright_when_none_is_configured(app, "sign in").await
}

#[laravel::test]
async fn should_fall_back_to_its_own_copyright_when_none_is_configured__dataset_sign_up(
    app: Application,
) -> laravel::Result<()> {
    should_fall_back_to_its_own_copyright_when_none_is_configured(app, "sign up").await
}

#[laravel::test]
async fn should_fall_back_to_its_own_copyright_when_none_is_configured__dataset_forgot_password(
    app: Application,
) -> laravel::Result<()> {
    should_fall_back_to_its_own_copyright_when_none_is_configured(app, "forgot password").await
}

#[laravel::test]
async fn should_fall_back_to_its_own_copyright_when_none_is_configured__dataset_reset_password(
    app: Application,
) -> laravel::Result<()> {
    should_fall_back_to_its_own_copyright_when_none_is_configured(app, "reset password").await
}
