//! Port of `packages/Webkul/Razorpay/tests/Unit/RazorpayPaymentTest.php`.

use app::payment::razorpay::RazorpayPayment;
use laravel::testing::prelude::*;

use crate::support::set_config;

// Configuration

#[laravel::test]
async fn should_return_the_correct_payment_method_code(_app: Application) -> laravel::Result<()> {
    let code = RazorpayPayment.code();

    assert_eq!(code, "razorpay");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_title_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.razorpay.title",
        json!("Razorpay Payment Gateway"),
    )])
    .await?;

    let title = RazorpayPayment.title().await?;

    assert_eq!(title, "Razorpay Payment Gateway");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_description_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.razorpay.description",
        json!("Pay securely using Razorpay"),
    )])
    .await?;

    let description = RazorpayPayment.description().await?;

    assert_eq!(description, "Pay securely using Razorpay");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_image_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.razorpay.image",
        json!("razorpay/custom-logo.png"),
    )])
    .await?;

    let image = RazorpayPayment.image().await?;

    assert!(image.contains("razorpay/custom-logo.png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_default_payment_method_image_when_not_configured(_app: Application) -> laravel::Result<()> {
    let image = RazorpayPayment.image().await?;

    assert!(image.contains("razorpay"), "unexpected image `{image}`");
    assert!(image.contains(".png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_merchant_name_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.razorpay.merchant_name", json!("Test Merchant"))]).await?;

    let merchant_name = RazorpayPayment.merchant_name().await?;

    assert_eq!(merchant_name.as_deref(), Some("Test Merchant"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_merchant_description_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.razorpay.merchant_desc",
        json!("Test Description"),
    )])
    .await?;

    let merchant_description = RazorpayPayment.merchant_description().await?;

    assert_eq!(merchant_description.as_deref(), Some("Test Description"));
    Ok(())
}

// Credentials

#[laravel::test]
async fn should_return_the_test_client_id_when_sandbox_mode_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        ("sales.payment_methods.razorpay.test_client_id", json!("test_key_123")),
        ("sales.payment_methods.razorpay.client_id", json!("live_key_456")),
    ])
    .await?;

    let client_id = RazorpayPayment.api_key().await?;

    assert_eq!(client_id.as_deref(), Some("test_key_123"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_live_client_id_when_sandbox_mode_is_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("0")),
        ("sales.payment_methods.razorpay.test_client_id", json!("test_key_123")),
        ("sales.payment_methods.razorpay.client_id", json!("live_key_456")),
    ])
    .await?;

    let client_id = RazorpayPayment.api_key().await?;

    assert_eq!(client_id.as_deref(), Some("live_key_456"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_test_client_secret_when_sandbox_mode_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        (
            "sales.payment_methods.razorpay.test_client_secret",
            json!("test_secret_123"),
        ),
        ("sales.payment_methods.razorpay.client_secret", json!("live_secret_456")),
    ])
    .await?;

    let client_secret = RazorpayPayment.api_secret().await?;

    assert_eq!(client_secret.as_deref(), Some("test_secret_123"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_live_client_secret_when_sandbox_mode_is_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("0")),
        (
            "sales.payment_methods.razorpay.test_client_secret",
            json!("test_secret_123"),
        ),
        ("sales.payment_methods.razorpay.client_secret", json!("live_secret_456")),
    ])
    .await?;

    let client_secret = RazorpayPayment.api_secret().await?;

    assert_eq!(client_secret.as_deref(), Some("live_secret_456"));
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_valid_in_sandbox_mode(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        ("sales.payment_methods.razorpay.test_client_id", json!("test_key_123")),
        (
            "sales.payment_methods.razorpay.test_client_secret",
            json!("test_secret_123"),
        ),
    ])
    .await?;

    let has_valid_credentials = RazorpayPayment.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_valid_in_production_mode(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("0")),
        ("sales.payment_methods.razorpay.client_id", json!("live_key_456")),
        ("sales.payment_methods.razorpay.client_secret", json!("live_secret_456")),
    ])
    .await?;

    let has_valid_credentials = RazorpayPayment.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_sandbox_credentials_are_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        ("sales.payment_methods.razorpay.test_client_id", json!("")),
        (
            "sales.payment_methods.razorpay.test_client_secret",
            json!("test_secret_123"),
        ),
    ])
    .await?;

    let has_valid_credentials = RazorpayPayment.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_production_credentials_are_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.sandbox", json!("0")),
        ("sales.payment_methods.razorpay.client_id", json!("live_key_456")),
        ("sales.payment_methods.razorpay.client_secret", json!("")),
    ])
    .await?;

    let has_valid_credentials = RazorpayPayment.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_not_be_available_when_the_credentials_are_invalid(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.razorpay.active", json!("1")),
        ("sales.payment_methods.razorpay.sandbox", json!("1")),
        ("sales.payment_methods.razorpay.test_client_id", json!("")),
    ])
    .await?;

    let is_available = RazorpayPayment.is_available().await?;

    assert!(!is_available);
    Ok(())
}

// Currencies

#[laravel::test]
async fn should_support_inr_and_not_usd(_app: Application) -> laravel::Result<()> {
    let is_inr_supported = RazorpayPayment.is_currency_supported("INR");

    let is_usd_supported = RazorpayPayment.is_currency_supported("USD");

    assert!(is_inr_supported);
    assert!(!is_usd_supported);
    Ok(())
}

#[laravel::test]
async fn should_return_the_list_of_supported_currencies(_app: Application) -> laravel::Result<()> {
    let currencies = RazorpayPayment.supported_currencies();

    assert!(currencies.iter().any(|currency| currency == "INR"));
    Ok(())
}
