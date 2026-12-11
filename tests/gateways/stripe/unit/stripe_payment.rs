//! Port of `packages/Webkul/Stripe/tests/Unit/StripePaymentTest.php`.

use app::payment::stripe::Stripe;
use laravel::testing::prelude::*;

use crate::support::{route, set_config};

// Configuration

#[laravel::test]
async fn should_return_the_correct_payment_method_code(_app: Application) -> laravel::Result<()> {
    let code = Stripe.code();

    assert_eq!(code, "stripe");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_title_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.stripe.title", json!("Stripe Payment Gateway"))]).await?;

    let title = Stripe.title().await?;

    assert_eq!(title, "Stripe Payment Gateway");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_description_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.stripe.description",
        json!("Pay securely using Stripe"),
    )])
    .await?;

    let description = Stripe.description().await?;

    assert_eq!(description, "Pay securely using Stripe");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_image_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.stripe.image", json!("stripe/custom-logo.png"))]).await?;

    let image = Stripe.image().await?;

    assert!(image.contains("stripe/custom-logo.png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_default_payment_method_image_when_not_configured(_app: Application) -> laravel::Result<()> {
    let image = Stripe.image().await?;

    assert!(image.contains("stripe"), "unexpected image `{image}`");
    assert!(image.contains(".png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_correct_redirect_url(_app: Application) -> laravel::Result<()> {
    let url = Stripe.redirect_url()?;

    assert_eq!(url, route("stripe.standard.redirect"));
    Ok(())
}

// Keys

#[laravel::test]
async fn should_return_the_test_api_key_when_sandbox_mode_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("test_key")),
        ("sales.payment_methods.stripe.api_key", json!("live_key")),
    ])
    .await?;

    let api_key = Stripe.api_key().await?;

    assert_eq!(api_key.as_deref(), Some("test_key"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_live_api_key_when_sandbox_mode_is_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("0")),
        ("sales.payment_methods.stripe.api_test_key", json!("test_key")),
        ("sales.payment_methods.stripe.api_key", json!("live_key")),
    ])
    .await?;

    let api_key = Stripe.api_key().await?;

    assert_eq!(api_key.as_deref(), Some("live_key"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_test_publishable_key_when_sandbox_mode_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        (
            "sales.payment_methods.stripe.api_test_publishable_key",
            json!("test_pub_key"),
        ),
        (
            "sales.payment_methods.stripe.api_publishable_key",
            json!("live_pub_key"),
        ),
    ])
    .await?;

    let publishable_key = Stripe.publishable_key().await?;

    assert_eq!(publishable_key.as_deref(), Some("test_pub_key"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_live_publishable_key_when_sandbox_mode_is_disabled(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("0")),
        (
            "sales.payment_methods.stripe.api_test_publishable_key",
            json!("test_pub_key"),
        ),
        (
            "sales.payment_methods.stripe.api_publishable_key",
            json!("live_pub_key"),
        ),
    ])
    .await?;

    let publishable_key = Stripe.publishable_key().await?;

    assert_eq!(publishable_key.as_deref(), Some("live_pub_key"));
    Ok(())
}

// Credentials

#[laravel::test]
async fn should_report_the_credentials_valid_in_sandbox_mode(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("test_key")),
        (
            "sales.payment_methods.stripe.api_test_publishable_key",
            json!("test_pub_key"),
        ),
    ])
    .await?;

    let has_valid_credentials = Stripe.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_valid_in_production_mode(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("0")),
        ("sales.payment_methods.stripe.api_key", json!("live_key")),
        (
            "sales.payment_methods.stripe.api_publishable_key",
            json!("live_pub_key"),
        ),
    ])
    .await?;

    let has_valid_credentials = Stripe.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_sandbox_credentials_are_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("")),
        (
            "sales.payment_methods.stripe.api_test_publishable_key",
            json!("test_pub_key"),
        ),
    ])
    .await?;

    let has_valid_credentials = Stripe.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_production_credentials_are_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.sandbox", json!("0")),
        ("sales.payment_methods.stripe.api_key", json!("live_key")),
        ("sales.payment_methods.stripe.api_publishable_key", json!("")),
    ])
    .await?;

    let has_valid_credentials = Stripe.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_not_be_available_when_the_credentials_are_invalid(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.stripe.active", json!("1")),
        ("sales.payment_methods.stripe.sandbox", json!("1")),
        ("sales.payment_methods.stripe.api_test_key", json!("")),
        ("sales.payment_methods.stripe.api_test_publishable_key", json!("")),
    ])
    .await?;

    let is_available = Stripe.is_available().await?;

    assert!(!is_available);
    Ok(())
}
