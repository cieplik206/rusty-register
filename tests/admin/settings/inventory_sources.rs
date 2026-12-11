//! Port of `packages/Webkul/Admin/tests/Feature/Settings/InventorySourcesTest.php`.

use app::models::inventory::InventorySource;
use app::support::faker::lexify;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// The inventory source fields both forms post, `country` kept to the characters `keep` allows
/// (the PHP tests' `preg_replace` on `fake()->country()`).
fn inventory_source_fields(code: &str, name: &str, keep: fn(char) -> bool) -> Value {
    json!({
        "code": code,
        "name": name,
        "priority": fake(|f| f.number(1u32..=10)),
        "contact_number": fake(|f| f.number(1_111_111_111u64..=9_999_999_999)),
        "contact_email": fake(|f| f.email()),
        "latitude": fake(|f| f.float(-90.0..=90.0)),
        "longitude": fake(|f| f.float(-180.0..=180.0)),
        "contact_name": fake(|f| f.name()),
        // `fake()->streetName()`.
        "street": fake(|f| f.street_address()),
        "country": fake(|f| f.country()).chars().filter(|c| keep(*c)).collect::<String>(),
        "state": fake(|f| f.state()),
        "city": fake(|f| f.city()),
        "postcode": fake(|f| f.postal_code()),
    })
}

// Index

#[laravel::test]
async fn should_return_the_inventory_sources_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.inventory_sources.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.inventory-sources.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.settings.inventory-sources.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_inventory_sources_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.inventory_sources.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_inventory_source_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.inventory_sources.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.inventory-sources.create.add-title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_inventory_source(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = fake(|f| lexify(f, "code????"));
    let name = fake(|f| f.name());

    app.post(route("admin.settings.inventory_sources.store"))
        .with_session(admin_session(&admin))
        .json(inventory_source_fields(&code, &name, |c| c.is_ascii_alphanumeric()))
        .await
        .assert_redirect_to(route("admin.settings.inventory_sources.index"));

    app.assert_database_has("inventory_sources", json!({ "code": code, "name": name }))
        .await;
    Ok(())
}

/// The create form sends the optional priority and coordinates empty; Bagisto's non-strict MySQL
/// stores `0`.
#[laravel::test]
async fn should_store_an_inventory_source_whose_priority_and_coordinates_are_left_empty(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = fake(|f| lexify(f, "code????"));
    let mut fields = inventory_source_fields(&code, &fake(|f| f.name()), |c| c.is_ascii_alphanumeric());
    for field in ["priority", "latitude", "longitude"] {
        fields[field] = json!("");
    }

    app.post(route("admin.settings.inventory_sources.store"))
        .with_session(admin_session(&admin))
        .json(fields)
        .await
        .assert_redirect_to(route("admin.settings.inventory_sources.index"));

    app.assert_database_has("inventory_sources", json!({ "code": code, "priority": 0 }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.inventory_sources.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"])
        .assert_invalid(&["contact_name"])
        .assert_invalid(&["contact_email"])
        .assert_invalid(&["contact_number"])
        .assert_invalid(&["street"])
        .assert_invalid(&["country"])
        .assert_invalid(&["state"])
        .assert_invalid(&["city"])
        .assert_invalid(&["postcode"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_inventory_source_edit_page(app: Application) -> laravel::Result<()> {
    let inventory_source = InventorySource::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.settings.inventory_sources.edit",
            vec![inventory_source.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.inventory-sources.edit.title", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_inventory_source(app: Application) -> laravel::Result<()> {
    let inventory_source = InventorySource::factory().create().await?;

    let admin = login_as_admin().await?;

    let code = fake(|f| lexify(f, "code????")).to_lowercase();
    let name = fake(|f| f.name());

    app.put(route_with(
        "admin.settings.inventory_sources.update",
        vec![inventory_source.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(inventory_source_fields(&code, &name, |c| {
        c.is_ascii_alphanumeric() || c.is_whitespace()
    }))
    .await
    .assert_redirect_to(route("admin.settings.inventory_sources.index"));

    app.assert_database_has(
        "inventory_sources",
        json!({ "id": inventory_source.id, "code": code, "name": name }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let inventory_source = InventorySource::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.settings.inventory_sources.update",
        vec![inventory_source.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["code"])
    .assert_invalid(&["name"])
    .assert_invalid(&["contact_name"])
    .assert_invalid(&["contact_email"])
    .assert_invalid(&["contact_number"])
    .assert_invalid(&["street"])
    .assert_invalid(&["country"])
    .assert_invalid(&["state"])
    .assert_invalid(&["city"])
    .assert_invalid(&["postcode"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_inventory_source(app: Application) -> laravel::Result<()> {
    let inventory_source = InventorySource::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.settings.inventory_sources.delete",
            vec![inventory_source.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.inventory-sources.delete-success", &[]),
    );

    app.assert_database_missing("inventory_sources", json!({ "id": inventory_source.id }))
        .await;
    Ok(())
}
