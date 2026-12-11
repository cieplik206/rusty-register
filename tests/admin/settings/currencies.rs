//! Port of `packages/Webkul/Admin/tests/Feature/Settings/CurrenciesTest.php`.

use app::events::{
    CurrencyCreated, CurrencyCreating, CurrencyDeleted, CurrencyDeleting, CurrencyUpdated, CurrencyUpdating,
};
use app::models::core::Currency;
use app::support::faker::lexify;
use app::support::translator::trans;
use laravel::event;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `uniqueCurrencyCode()`: a three letter currency code no currency holds yet.
async fn unique_currency_code() -> laravel::Result<String> {
    loop {
        let code = fake(|f| lexify(f, "???")).to_uppercase();

        if Currency::query()
            .filter(Currency::code.eq(&code))
            .first()
            .await?
            .is_none()
        {
            return Ok(code);
        }
    }
}

// Index

#[laravel::test]
async fn should_return_the_currencies_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.currencies.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.currencies.index.title", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.settings.currencies.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_currencies_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.currencies.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_currency(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_currency_code().await?;
    let name = fake(|f| f.name());
    let symbol = fake(|f| f.pick(&["€", "£", "¥", "A$", "CHF", "C$", "¥", "R$"]).to_string());
    let decimal = fake(|f| f.number(1u32..=4));
    let currency_position = fake(|f| {
        f.pick(&["left", "left_with_space", "right", "right_with_space"])
            .to_string()
    });

    let response = app
        .post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": name,
            "symbol": symbol,
            "decimal": decimal,
            "group_separator": ",",
            "decimal_separator": ".",
            "currency_position": currency_position,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.currencies.index.create-success", &[]),
    );

    app.assert_database_has(
        "currencies",
        json!({
            "code": code,
            "name": name,
            "symbol": symbol,
            "decimal": decimal,
            "currency_position": currency_position,
        }),
    )
    .await;
    Ok(())
}

/// The create form sends the optional decimal places empty; Bagisto's non-strict MySQL stores `0`.
#[laravel::test]
async fn should_store_a_currency_whose_decimal_places_are_left_empty(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = unique_currency_code().await?;

    app.post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": fake(|f| f.name()),
            "symbol": "",
            "decimal": "",
            "group_separator": "",
            "decimal_separator": "",
            "currency_position": "",
        }))
        .await
        .assert_ok();

    app.assert_database_has("currencies", json!({ "code": code, "decimal": 0 }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_the_code_belongs_to_another_currency_on_store(
    app: Application,
) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "code": currency.code, "name": fake(|f| f.name()) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_currency_details_for_edit(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.settings.currencies.edit", vec![currency.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_fragment(serde_json::to_value(&currency)?);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_currency(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());

    let response = app
        .put(route("admin.settings.currencies.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": currency.id, "name": name }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.currencies.index.update-success", &[]),
    );

    app.assert_database_has("currencies", json!({ "id": currency.id, "name": name }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.currencies.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": currency.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_currency(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.settings.currencies.delete", vec![currency.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.currencies.index.delete-success", &[]),
    );

    app.assert_database_missing("currencies", json!({ "id": currency.id }))
        .await;
    Ok(())
}

// Events

#[laravel::test]
async fn should_announce_a_currency_creation_exactly_once_from_the_controller(app: Application) -> laravel::Result<()> {
    let events = event::fake();

    let admin = login_as_admin().await?;

    let code = unique_currency_code().await?;

    app.post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": fake(|f| f.name()),
            "symbol": "kr",
            "decimal": 2,
            "group_separator": ",",
            "decimal_separator": ".",
            "currency_position": "left",
        }))
        .await
        .assert_ok();

    events.assert_dispatched_times::<CurrencyCreating>(1);

    events.assert_dispatched_times::<CurrencyCreated>(1);

    events.assert_dispatched_where::<CurrencyCreated>(|event| event.currency.code == code);
    Ok(())
}

#[laravel::test]
async fn should_announce_a_currency_update_exactly_once_carrying_the_id_then_the_model(
    app: Application,
) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());

    app.put(route("admin.settings.currencies.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": currency.id, "name": name }))
        .await
        .assert_ok();

    events.assert_dispatched_times::<CurrencyUpdating>(1);

    events.assert_dispatched_times::<CurrencyUpdated>(1);

    events.assert_dispatched_where::<CurrencyUpdating>(|event| event.id == currency.id);

    events.assert_dispatched_where::<CurrencyUpdated>(|event| event.currency.name == name);
    Ok(())
}

#[laravel::test]
async fn should_announce_a_currency_deletion_exactly_once_from_the_repository(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.currencies.delete", vec![currency.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched_times::<CurrencyDeleting>(1);

    events.assert_dispatched_times::<CurrencyDeleted>(1);

    events.assert_dispatched_where::<CurrencyDeleted>(|event| event.id == currency.id);
    Ok(())
}
