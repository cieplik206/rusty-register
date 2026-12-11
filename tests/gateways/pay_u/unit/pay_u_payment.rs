//! Port of `packages/Webkul/PayU/tests/Unit/PayUPaymentTest.php`.

use app::payment::pay_u::PayU;
use laravel::testing::prelude::*;

use crate::signatures::sha512_hex;
use crate::support::{merge, route, set_config};

// Configuration

#[laravel::test]
async fn should_return_the_correct_payment_method_code(_app: Application) -> laravel::Result<()> {
    let code = PayU.code();

    assert_eq!(code, "payu");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_title_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.title", json!("PayU Payment Gateway"))]).await?;

    let title = PayU.title().await?;

    assert_eq!(title, "PayU Payment Gateway");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_description_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payu.description",
        json!("Pay securely using PayU"),
    )])
    .await?;

    let description = PayU.description().await?;

    assert_eq!(description, "Pay securely using PayU");
    Ok(())
}

#[laravel::test]
async fn should_return_the_merchant_key_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payu.merchant_key",
        json!("test_merchant_key_123"),
    )])
    .await?;

    let merchant_key = PayU.merchant_key().await?;

    assert_eq!(merchant_key.as_deref(), Some("test_merchant_key_123"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_merchant_salt_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payu.merchant_salt",
        json!("test_merchant_salt_456"),
    )])
    .await?;

    let merchant_salt = PayU.merchant_salt().await?;

    assert_eq!(merchant_salt.as_deref(), Some("test_merchant_salt_456"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_image_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.image", json!("payu/custom-logo.png"))]).await?;

    let image = PayU.image().await?;

    assert!(image.contains("payu/custom-logo.png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_default_payment_method_image_when_not_configured(_app: Application) -> laravel::Result<()> {
    let image = PayU.image().await?;

    assert!(image.contains("payu"), "unexpected image `{image}`");
    assert!(image.contains(".png"), "unexpected image `{image}`");
    Ok(())
}

#[laravel::test]
async fn should_return_the_redirect_url_for_the_payment(_app: Application) -> laravel::Result<()> {
    let redirect_url = PayU.redirect_url()?;

    assert_eq!(redirect_url, route("payu.redirect"));
    Ok(())
}

// Sandbox Mode

#[laravel::test]
async fn should_report_sandbox_mode_as_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.sandbox", json!("1"))]).await?;

    let is_sandbox = PayU.is_sandbox().await?;

    assert!(is_sandbox);
    Ok(())
}

#[laravel::test]
async fn should_report_sandbox_mode_as_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.sandbox", json!("0"))]).await?;

    let is_sandbox = PayU.is_sandbox().await?;

    assert!(!is_sandbox);
    Ok(())
}

#[laravel::test]
async fn should_return_the_sandbox_payment_url_when_sandbox_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.sandbox", json!("1"))]).await?;

    let payment_url = PayU.payment_url().await?;

    assert_eq!(payment_url, "https://test.payu.in/_payment");
    Ok(())
}

#[laravel::test]
async fn should_return_the_production_payment_url_when_sandbox_is_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payu.sandbox", json!("0"))]).await?;

    let payment_url = PayU.payment_url().await?;

    assert_eq!(payment_url, "https://secure.payu.in/_payment");
    Ok(())
}

// Credentials

#[laravel::test]
async fn should_report_the_credentials_as_valid(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("test_key")),
        ("sales.payment_methods.payu.merchant_salt", json!("test_salt")),
    ])
    .await?;

    let has_valid_credentials = PayU.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_merchant_key_is_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("")),
        ("sales.payment_methods.payu.merchant_salt", json!("test_salt")),
    ])
    .await?;

    let has_valid_credentials = PayU.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_merchant_salt_is_missing(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("test_key")),
        ("sales.payment_methods.payu.merchant_salt", json!("")),
    ])
    .await?;

    let has_valid_credentials = PayU.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_not_be_available_when_the_credentials_are_invalid(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.active", json!("1")),
        ("sales.payment_methods.payu.merchant_key", json!("")),
    ])
    .await?;

    let is_available = PayU.is_available().await?;

    assert!(!is_available);
    Ok(())
}

// Hashing

#[laravel::test]
async fn should_generate_the_correct_payment_hash(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("TEST_KEY")),
        ("sales.payment_methods.payu.merchant_salt", json!("TEST_SALT")),
    ])
    .await?;

    let txnid = "TXN123";
    let amount = 100.50;
    let product_info = "Test Product";
    let firstname = "John";
    let email = "john@example.com";
    let udf1 = "456";

    let hash = PayU
        .generate_hash(txnid, amount, product_info, firstname, email, udf1)
        .await?;

    let expected_hash_string = "TEST_KEY|TXN123|100.5|Test Product|John|john@example.com|456||||||||||TEST_SALT";

    let expected_hash = sha512_hex(expected_hash_string).to_lowercase();

    assert_eq!(hash, expected_hash);
    Ok(())
}

#[laravel::test]
async fn should_verify_the_hash_of_a_pay_u_response(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("TEST_KEY")),
        ("sales.payment_methods.payu.merchant_salt", json!("TEST_SALT")),
    ])
    .await?;

    let response = json!({
        "status": "success",
        "firstname": "John",
        "amount": "100.50",
        "txnid": "TXN123",
        "key": "TEST_KEY",
        "productinfo": "Test Product",
        "email": "john@example.com",
        "udf1": "456",
    });

    let hash_string = "TEST_SALT|success||||||||||456|john@example.com|John|Test Product|100.50|TXN123|TEST_KEY";

    let response = merge(response, json!({ "hash": sha512_hex(hash_string).to_lowercase() }));

    let is_valid = PayU.verify_hash(&response).await?;

    assert!(is_valid);
    Ok(())
}

#[laravel::test]
async fn should_reject_an_invalid_hash_in_a_pay_u_response(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payu.merchant_key", json!("TEST_KEY")),
        ("sales.payment_methods.payu.merchant_salt", json!("TEST_SALT")),
    ])
    .await?;

    let response = json!({
        "status": "success",
        "firstname": "John",
        "amount": "100.50",
        "txnid": "TXN123",
        "key": "TEST_KEY",
        "productinfo": "Test Product",
        "email": "john@example.com",
        "udf1": "456",
        "hash": "invalid_hash_value",
    });

    let is_valid = PayU.verify_hash(&response).await?;

    assert!(!is_valid);
    Ok(())
}
