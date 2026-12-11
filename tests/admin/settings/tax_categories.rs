//! Port of `packages/Webkul/Admin/tests/Feature/Settings/TaxCategoriesTest.php`.

use app::models::tax::{TaxCategory, TaxRate};
use app::support::faker::numerify;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `TaxRate::factory()->count(2)->create()->pluck('id')->toArray()`.
async fn two_tax_rate_ids() -> laravel::Result<Vec<u32>> {
    Ok(TaxRate::factory()
        .count(2)
        .create()
        .await?
        .iter()
        .map(|rate| rate.id)
        .collect())
}

/// `fake()->sentence(10)`: a sentence of about ten words.
fn sentence_of_ten_words() -> String {
    let words = fake(|f| f.words(10));
    let mut sentence = app::support::php::ucfirst(&words);
    sentence.push('.');
    sentence
}

// Index

#[laravel::test]
async fn should_return_the_tax_category_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.taxes.categories.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.taxes.categories.index.title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_tax_category_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.settings.taxes.categories.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_tax_category(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let code = fake(|f| numerify(f, "code#######"));
    let name = fake(|f| f.words(2));
    let description = sentence_of_ten_words();

    let response = app
        .post(route("admin.settings.taxes.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": name,
            "description": description,
            "taxrates": two_tax_rate_ids().await?,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.taxes.categories.index.create-success", &[]),
    );

    app.assert_database_has(
        "tax_categories",
        json!({ "code": code, "name": name, "description": description }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.settings.taxes.categories.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["taxrates"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_tax_category_details_for_edit(app: Application) -> laravel::Result<()> {
    let tax_category = TaxCategory::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.settings.taxes.categories.edit",
        vec![tax_category.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_tax_category(app: Application) -> laravel::Result<()> {
    let tax_category = TaxCategory::factory().create().await?;

    let admin = login_as_admin().await?;

    let code = fake(|f| numerify(f, "code#######"));
    let name = fake(|f| f.words(2));
    let description = sentence_of_ten_words();

    app.put(route("admin.settings.taxes.categories.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": tax_category.id,
            "code": code,
            "name": name,
            "description": description,
            "taxrates": two_tax_rate_ids().await?,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.settings.taxes.categories.index.update-success", &[]),
        );

    app.assert_database_has(
        "tax_categories",
        json!({
            "id": tax_category.id,
            "code": code,
            "name": name,
            "description": description,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let tax_category = TaxCategory::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.taxes.categories.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": tax_category.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["taxrates"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_tax_category(app: Application) -> laravel::Result<()> {
    let tax_category = TaxCategory::factory().create().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.settings.taxes.categories.delete",
        vec![tax_category.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_ok()
    .assert_json_path(
        "message",
        trans("admin::app.settings.taxes.categories.index.delete-success", &[]),
    );

    app.assert_database_missing("tax_categories", json!({ "id": tax_category.id }))
        .await;
    Ok(())
}
