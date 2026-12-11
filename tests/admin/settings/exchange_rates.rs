//! Port of `packages/Webkul/Admin/tests/Feature/Settings/ExchangeRatesTest.php`.

use app::models::core::{Currency, CurrencyExchangeRate};
use app::support::translator::trans;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `CurrencyExchangeRate::factory()->create(['target_currency' => Currency::factory()->create()->id])`.
async fn create_exchange_rate() -> laravel::Result<CurrencyExchangeRate> {
    let currency = Currency::factory().create().await?;

    create!(CurrencyExchangeRate::factory() {
        target_currency: currency.id
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_exchange_rate_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.exchange_rates.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.exchange-rates.index.title", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.settings.exchange-rates.index.create-btn", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.settings.exchange-rates.index.update-rates", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_exchange_rate_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.exchange_rates.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_exchange_rate(app: Application) -> laravel::Result<()> {
    let currency = create!(Currency::factory() { code: "EUR", name: "Euro" }).await?;

    let admin = login_as_admin().await?;

    let rate = fake(|f| f.number(1u32..=100));

    let response = app
        .post(route("admin.settings.exchange_rates.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "rate": rate, "target_currency": currency.id }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.exchange-rates.index.create-success", &[]),
    );

    app.assert_database_has(
        "currency_exchange_rates",
        json!({ "rate": rate, "target_currency": currency.id }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.exchange_rates.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["target_currency"])
        .assert_invalid(&["rate"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_exchange_rate_data_for_edit(app: Application) -> laravel::Result<()> {
    let exchange_rate = create_exchange_rate().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.settings.exchange_rates.edit",
        vec![exchange_rate.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.exchangeRate.id", exchange_rate.id)
    .assert_json_path("data.exchangeRate.target_currency", exchange_rate.target_currency);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_exchange_rate(app: Application) -> laravel::Result<()> {
    let exchange_rate = create_exchange_rate().await?;

    let admin = login_as_admin().await?;

    let rate = fake(|f| f.number(1u32..=100));

    app.put(route("admin.settings.exchange_rates.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": exchange_rate.id,
            "rate": rate,
            "target_currency": exchange_rate.target_currency,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.settings.exchange-rates.index.update-success", &[]),
        );

    app.assert_database_has(
        "currency_exchange_rates",
        json!({ "id": exchange_rate.id, "rate": rate }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let exchange_rate = create_exchange_rate().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.exchange_rates.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": exchange_rate.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["target_currency"])
        .assert_invalid(&["rate"]);
    Ok(())
}

// Update Rates

#[laravel::test]
async fn should_update_rates_from_the_configured_exchange_rate_service(app: Application) -> laravel::Result<()> {
    let currency = create!(Currency::factory() { code: "EUR", name: "Euro" }).await?;

    let _http = client::fake().with(
        "*",
        json!({
            "result": "success",
            "conversion_rates": { "EUR": 0.85 },
        }),
    );

    let admin = login_as_admin().await?;

    app.get(route("admin.settings.exchange_rates.update_rates"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.settings.exchange_rates.index"))
        .assert_session_has(
            "success",
            trans("admin::app.settings.exchange-rates.index.update-success", &[]),
        );

    app.assert_database_has(
        "currency_exchange_rates",
        json!({ "target_currency": currency.id, "rate": 0.85 }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_flash_a_generic_message_instead_of_the_raw_error_when_the_exchange_rate_service_fails(
    app: Application,
) -> laravel::Result<()> {
    let _http = client::fake().with(
        "*",
        json!({
            "result": "error",
            "error-type": "invalid-key",
        }),
    );

    let admin = login_as_admin().await?;

    app.get(route("admin.settings.exchange_rates.update_rates"))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.settings.exchange_rates.index"))
        .assert_session_missing("success")
        .assert_session_has(
            "error",
            trans("admin::app.settings.exchange-rates.index.update-rates-error", &[]),
        )
        .assert_session_where("error", |error: String| !error.contains("invalid-key"));
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_exchange_rate(app: Application) -> laravel::Result<()> {
    let exchange_rate = create_exchange_rate().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.settings.exchange_rates.delete",
            vec![exchange_rate.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.exchange-rates.index.delete-success", &[]),
    );

    app.assert_database_missing("currency_exchange_rates", json!({ "id": exchange_rate.id }))
        .await;
    Ok(())
}
