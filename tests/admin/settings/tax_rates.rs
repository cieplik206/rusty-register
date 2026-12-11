//! Port of `packages/Webkul/Admin/tests/Feature/Settings/TaxRatesTest.php`.

use app::models::tax::TaxRate;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_tax_rate_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.taxes.rates.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.taxes.rates.index.title", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.settings.taxes.rates.index.button-title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_tax_rate_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.taxes.rates.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_tax_rate_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.taxes.rates.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.taxes.rates.create.title", &[]));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_tax_rate(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let identifier = fake(|f| f.unique().word()).to_lowercase();
    let country = fake(|f| f.country_code());
    let tax_rate = fake(|f| f.number(1u32..=50));

    app.post(route("admin.settings.taxes.rates.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "identifier": identifier,
            "country": country,
            "state": fake(|f| f.state()),
            "tax_rate": tax_rate,
        }))
        .await
        .assert_redirect_to(route("admin.settings.taxes.rates.index"));

    app.assert_database_has(
        "tax_rates",
        json!({ "identifier": identifier, "country": country, "tax_rate": tax_rate }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.taxes.rates.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["identifier"])
        .assert_invalid(&["country"])
        .assert_invalid(&["tax_rate"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_tax_rate_edit_page(app: Application) -> laravel::Result<()> {
    let tax_rate = TaxRate::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.settings.taxes.rates.edit", vec![tax_rate.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.taxes.rates.edit.title", &[]));
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_tax_rate(app: Application) -> laravel::Result<()> {
    let tax_rate = TaxRate::factory().create().await?;

    let admin = login_as_admin().await?;

    let identifier = fake(|f| f.unique().word()).to_lowercase();
    let country = fake(|f| f.country_code());

    app.put(route_with(
        "admin.settings.taxes.rates.update",
        vec![tax_rate.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "identifier": identifier,
        "country": country,
        "tax_rate": tax_rate.tax_rate,
    }))
    .await
    .assert_redirect_to(route("admin.settings.taxes.rates.index"));

    app.assert_database_has(
        "tax_rates",
        json!({ "id": tax_rate.id, "identifier": identifier, "country": country }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let tax_rate = TaxRate::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.settings.taxes.rates.update",
        vec![tax_rate.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["identifier"])
    .assert_invalid(&["country"])
    .assert_invalid(&["tax_rate"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_tax_rate(app: Application) -> laravel::Result<()> {
    let tax_rate = TaxRate::factory().create().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.settings.taxes.rates.delete",
        vec![tax_rate.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_ok()
    .assert_json_path("message", trans("admin::app.settings.taxes.rates.delete-success", &[]));

    app.assert_database_missing("tax_rates", json!({ "id": tax_rate.id }))
        .await;
    Ok(())
}
