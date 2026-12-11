//! Port of `packages/Webkul/PayGlocal/tests/Unit/PayGlocalPaymentTest.php`.

use app::models::checkout::Cart;
use app::payment::pay_glocal::{PayGlocal, PayGlocalPaymentStatus};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::pay_glocal::test_key_pair;
use crate::support::product::decimal;
use crate::support::{merge, route, set_config};

/// `payGlocalCartStub()`: the smallest cart `initiatePayment` accepts, with its totals, its
/// currency and no billing address. PHP's is an anonymous object with id 1; here it is a stored
/// cart.
async fn pay_glocal_cart_stub() -> laravel::Result<Cart> {
    create!(Cart::factory() {
        grand_total: decimal(338.95),
        base_grand_total: decimal(338.95),
        cart_currency_code: "INR",
        base_currency_code: "INR",
    })
    .await
}

/// `configurePayGlocalCredentials($overrides)`: a complete, usable set of credentials, with the
/// given values replaced.
async fn configure_pay_glocal_credentials(overrides: Value) -> laravel::Result<()> {
    let keys = test_key_pair();

    let credentials = merge(
        json!({
            "merchant_id": "test_merchant",
            "public_key_id": "test_public_kid",
            "private_key_id": "test_private_kid",
            "payglocal_public_key": keys.public,
            "merchant_private_key": keys.private,
            "accepted_currencies": "USD,INR",
        }),
        overrides,
    );

    for (field, value) in credentials.as_object().expect("the credentials are an object") {
        set_config(&[(&format!("sales.payment_methods.payglocal.{field}"), value.clone())]).await?;
    }

    Ok(())
}

// Configuration

#[laravel::test]
async fn should_return_the_correct_payment_method_code(_app: Application) -> laravel::Result<()> {
    let code = PayGlocal.code();

    assert_eq!(code, "payglocal");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_title_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payglocal.title",
        json!("PayGlocal Payment Gateway"),
    )])
    .await?;

    let title = PayGlocal.title().await?;

    assert_eq!(title, "PayGlocal Payment Gateway");
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_description_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payglocal.description",
        json!("Pay securely using PayGlocal"),
    )])
    .await?;

    let description = PayGlocal.description().await?;

    assert_eq!(description, "Pay securely using PayGlocal");
    Ok(())
}

#[laravel::test]
async fn should_return_the_merchant_credentials_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.payment_methods.payglocal.merchant_id", json!("test_merchant")),
        (
            "sales.payment_methods.payglocal.public_key_id",
            json!("test_public_kid"),
        ),
        (
            "sales.payment_methods.payglocal.private_key_id",
            json!("test_private_kid"),
        ),
    ])
    .await?;

    assert_eq!(PayGlocal.merchant_id().await?.as_deref(), Some("test_merchant"));
    assert_eq!(PayGlocal.public_key_id().await?.as_deref(), Some("test_public_kid"));
    assert_eq!(PayGlocal.private_key_id().await?.as_deref(), Some("test_private_kid"));
    Ok(())
}

#[laravel::test]
async fn should_return_the_sandbox_base_url_when_sandbox_mode_is_enabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payglocal.sandbox", json!("1"))]).await?;

    let base_url = PayGlocal.base_url().await?;

    assert!(PayGlocal.is_sandbox().await?);
    assert_eq!(base_url, PayGlocal::SANDBOX_URL);
    Ok(())
}

#[laravel::test]
async fn should_return_the_production_base_url_when_sandbox_mode_is_disabled(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payglocal.sandbox", json!("0"))]).await?;

    let base_url = PayGlocal.base_url().await?;

    assert!(!PayGlocal.is_sandbox().await?);
    assert_eq!(base_url, PayGlocal::PRODUCTION_URL);
    Ok(())
}

#[laravel::test]
async fn should_return_the_payment_method_image_from_configuration(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payglocal.image",
        json!("payglocal/custom-logo.png"),
    )])
    .await?;

    let image = PayGlocal.image().await?;

    assert!(image.contains("payglocal/custom-logo.png"), "{image}");
    Ok(())
}

#[laravel::test]
async fn should_return_the_default_payment_method_image_when_not_configured(_app: Application) -> laravel::Result<()> {
    let image = PayGlocal.image().await?;

    assert!(image.contains("payglocal"), "{image}");
    assert!(image.contains(".png"), "{image}");
    Ok(())
}

#[laravel::test]
async fn should_return_the_correct_redirect_url(_app: Application) -> laravel::Result<()> {
    let url = PayGlocal.redirect_url()?;

    assert_eq!(url, route("payglocal.redirect"));
    Ok(())
}

// Credentials

#[laravel::test]
async fn should_report_the_credentials_valid_when_all_are_configured(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({})).await?;

    let has_valid_credentials = PayGlocal.has_valid_credentials().await?;

    assert!(has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_the_merchant_id_is_missing(
    _app: Application,
) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({ "merchant_id": "" })).await?;

    let has_valid_credentials = PayGlocal.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_credentials_invalid_when_a_key_id_is_missing(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({ "public_key_id": "" })).await?;

    let has_valid_credentials = PayGlocal.has_valid_credentials().await?;

    assert!(!has_valid_credentials);
    Ok(())
}

#[laravel::test]
async fn should_report_the_keys_usable_when_they_parse(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({})).await?;

    let has_usable_keys = PayGlocal.has_usable_keys().await?;

    assert!(has_usable_keys);
    Ok(())
}

#[laravel::test]
async fn should_report_the_keys_unusable_when_they_cannot_be_parsed(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({
        "payglocal_public_key": "not-a-real-pem",
        "merchant_private_key": "not-a-real-pem",
    }))
    .await?;

    assert!(PayGlocal.has_valid_credentials().await?);
    assert!(!PayGlocal.has_usable_keys().await?);
    Ok(())
}

#[laravel::test]
async fn should_report_the_keys_unusable_when_they_are_missing(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({
        "payglocal_public_key": "",
        "merchant_private_key": "",
    }))
    .await?;

    let has_usable_keys = PayGlocal.has_usable_keys().await?;

    assert!(!has_usable_keys);
    Ok(())
}

// Availability And Currencies

#[laravel::test]
async fn should_not_be_available_when_the_credentials_are_missing(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payglocal.active", json!("1"))]).await?;

    configure_pay_glocal_credentials(json!({
        "payglocal_public_key": "",
        "merchant_private_key": "",
    }))
    .await?;

    let is_available = PayGlocal.is_available().await?;

    assert!(!is_available);
    Ok(())
}

#[laravel::test]
async fn should_still_be_offered_when_the_currency_is_not_accepted(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payglocal.active", json!("1"))]).await?;

    configure_pay_glocal_credentials(json!({ "accepted_currencies": "EUR" })).await?;

    let is_available = PayGlocal.is_available().await?;

    assert!(is_available);
    assert!(!PayGlocal.is_currency_supported("USD").await?);
    Ok(())
}

#[laravel::test]
async fn should_return_the_accepted_currencies_as_a_list(_app: Application) -> laravel::Result<()> {
    set_config(&[(
        "sales.payment_methods.payglocal.accepted_currencies",
        json!("USD, INR ,EUR"),
    )])
    .await?;

    let currencies = PayGlocal.accepted_currencies().await?;

    assert_eq!(currencies, ["USD", "INR", "EUR"]);
    Ok(())
}

#[laravel::test]
async fn should_accept_a_currency_regardless_of_case(_app: Application) -> laravel::Result<()> {
    set_config(&[("sales.payment_methods.payglocal.accepted_currencies", json!("USD,INR"))]).await?;

    assert!(PayGlocal.is_currency_supported("inr").await?);
    assert!(PayGlocal.is_currency_supported("USD").await?);
    assert!(!PayGlocal.is_currency_supported("EUR").await?);
    Ok(())
}

#[laravel::test]
async fn should_charge_in_the_store_currency_rather_than_the_one_the_customer_is_browsing_in(
    _app: Application,
) -> laravel::Result<()> {
    // PHP's is an anonymous object carrying only these four values; here it is a stored cart.
    let cart = create!(Cart::factory() {
        grand_total: decimal(1.00),
        base_grand_total: decimal(80.00),
        cart_currency_code: "USD",
        base_currency_code: "INR",
    })
    .await?;

    assert_eq!(PayGlocal.currency(&cart).await?, "INR");
    Ok(())
}

// Gateway Requests

#[laravel::test]
async fn should_read_the_redirect_and_status_urls_out_of_an_initiated_payment(
    _app: Application,
) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({})).await?;

    let _http = client::fake().with(
        "*/gl/v1/payments/initiate/paycollect",
        client::response().status(200).json(json!({
            "gid": "gl_o-a1c803266de57f693f1k0lTX2",
            "status": "SENT_FOR_AUTHENTICATION",
            "message": "Transaction is sent for authentication",
            "data": {
                "redirectUrl": "https://api.uat.pygcl.com/gl/payflow-ui/?x-gl-token=token",
                "statusUrl": "https://api.uat.pygcl.com/gl/v1/payments/gl_o-a1c803266de57f693f1k0lTX2/status?x-gl-token=token",
            },
        })),
    );

    let response = PayGlocal
        .initiate_payment(&pay_glocal_cart_stub().await?, "PGL1TTEST")
        .await?
        .expect("PayGlocal started the payment");

    assert_eq!(response["gid"], "gl_o-a1c803266de57f693f1k0lTX2");
    assert_eq!(
        response["redirectUrl"],
        "https://api.uat.pygcl.com/gl/payflow-ui/?x-gl-token=token"
    );
    assert!(
        response["statusUrl"]
            .as_str()
            .is_some_and(|url| url.contains("/status?x-gl-token=token")),
        "{response}"
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_initiated_payment_that_carries_nowhere_to_send_the_customer(
    _app: Application,
) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({})).await?;

    let _http = client::fake().with(
        "*/gl/v1/payments/initiate/paycollect",
        client::response().status(200).json(json!({
            "gid": "gl_o-test",
            "data": {
                "statusUrl": "https://api.uat.pygcl.com/gl/v1/payments/gl_o-test/status?x-gl-token=token",
            },
        })),
    );

    let response = PayGlocal
        .initiate_payment(&pay_glocal_cart_stub().await?, "PGL1TTEST")
        .await?;

    assert_eq!(response, None);
    Ok(())
}

#[laravel::test]
async fn should_return_null_when_pay_glocal_rejects_the_initiate_request(_app: Application) -> laravel::Result<()> {
    configure_pay_glocal_credentials(json!({})).await?;

    let _http = client::fake().with(
        "*/gl/v1/payments/initiate/paycollect",
        client::response().status(401).json(json!({
            "gid": "gl_a1c749eb78e03a33",
            "status": "REQUEST_ERROR",
            "message": "Authentication failed, please contact support",
        })),
    );

    let response = PayGlocal
        .initiate_payment(&pay_glocal_cart_stub().await?, "PGL1TTEST")
        .await?;

    assert_eq!(response, None);
    Ok(())
}

#[laravel::test]
async fn should_read_the_payment_status_out_of_the_status_api(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "*/status*",
        client::response().status(200).json(json!({
            "gid": "gl_a1c7fa4ddc487f1cf25uut0lTX2",
            "status": "SENT_FOR_CAPTURE",
            "message": "Transaction is sent_for_capture",
            "reasonCode": "GL-201-001",
            "data": {
                "gid": "gl_o-a1c7fa4ddc487f1cfuut0lTX2",
                "status": "SENT_FOR_CAPTURE",
                "Amount": "338.95",
                "txnCurrency": "INR",
                "merchantTxnId": "PGL39T3CEV9U2URZ",
            },
            "errors": null,
        })),
    );

    let response = PayGlocal
        .transaction_status(Some(
            "https://api.uat.pygcl.com/gl/v1/payments/gl_o-test/status?x-gl-token=token",
        ))
        .await?
        .expect("the status API was read");

    assert_eq!(response["status"], "SENT_FOR_CAPTURE");
    assert_eq!(response["data"]["txnCurrency"], "INR");
    assert!(
        PayGlocalPaymentStatus::try_from_value(response["status"].as_str().unwrap_or_default())
            .expect("a status PayGlocal reports")
            .is_successful()
    );
    Ok(())
}

#[laravel::test]
async fn should_return_null_when_the_status_api_cannot_be_read(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "*/status*",
        client::response().status(401).json(json!({
            "gid": "gl_a1c6e3ecc919bb2c",
            "status": "REQUEST_ERROR",
            "message": "Authentication failed, please contact support",
        })),
    );

    let response = PayGlocal
        .transaction_status(Some("https://api.uat.pygcl.com/gl/v1/payments/gl_o-test/status"))
        .await?;

    assert_eq!(response, None);
    Ok(())
}

#[laravel::test]
async fn should_return_null_without_calling_pay_glocal_when_there_is_no_status_url(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake();

    let response = PayGlocal.transaction_status(None).await?;

    assert_eq!(response, None);

    http.assert_nothing_sent();
    Ok(())
}

// Transaction References

#[laravel::test]
async fn should_generate_a_merchant_transaction_id_carrying_the_cart_id(_app: Application) -> laravel::Result<()> {
    let merchant_txn_id = PayGlocal.generate_merchant_txn_id(42);

    assert!(merchant_txn_id.starts_with("PGL42T"), "{merchant_txn_id}");
    assert_ne!(merchant_txn_id, PayGlocal.generate_merchant_txn_id(42));
    Ok(())
}

#[laravel::test]
async fn should_read_the_cart_out_of_a_merchant_transaction_id(_app: Application) -> laravel::Result<()> {
    assert_eq!(PayGlocal.parse_cart_id(Some("PGL28TPQWIXAHJ3F")), Some(28));
    assert_eq!(PayGlocal.parse_cart_id(Some("nonsense")), None);
    assert_eq!(PayGlocal.parse_cart_id(None), None);
    Ok(())
}

#[laravel::test]
async fn should_read_the_captured_amount_and_currency_out_of_what_pay_glocal_reports(
    _app: Application,
) -> laravel::Result<()> {
    let status_body = json!({ "data": { "Amount": "42.99", "txnCurrency": "inr" } });

    let claims = json!({ "Amount": "42.99", "merchantTxnId": "PGL28TPQWIXAHJ3F" });

    assert_eq!(PayGlocal.captured_amount(&status_body), Some(42.99));
    assert_eq!(PayGlocal.captured_currency(&status_body).as_deref(), Some("INR"));
    assert_eq!(PayGlocal.captured_amount(&claims), Some(42.99));
    assert_eq!(
        PayGlocal.reported_merchant_txn_id(&claims).as_deref(),
        Some("PGL28TPQWIXAHJ3F")
    );
    Ok(())
}
