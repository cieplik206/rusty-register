//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA/CustomFieldTest.php`.

use app::models::rma::RMACustomField;
use app::support::faker::lexify;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::get_json;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `RMACustomField::create([...])`: an active text field at the position, its code drawn from the
/// pattern.
async fn text_field(code_pattern: &'static str, position: i32) -> laravel::Result<RMACustomField> {
    let (label, code) = fake(move |fake| (fake.words(2), lexify(fake, code_pattern)));

    create!(RMACustomField {
        label: label,
        code: code,
        position: position,
        r#type: "text",
        status: true,
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_rma_custom_fields_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.rma.custom_fields.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.custom-field.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_rma_custom_fields_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.rma.custom_fields.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_rma_custom_field_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.rma.custom_fields.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.custom-field.create.create-title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_text_type_custom_field(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let (label, code) = fake(|fake| (fake.words(2), lexify(fake, "field_????")));

    get_json(app.post(route("admin.sales.rma.custom_fields.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "label": label,
            "code": code,
            "position": 1,
            "type": "text",
            "status": 1,
        }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "rma_custom_fields",
        json!({
            "label": label,
            "code": code,
            "type": "text",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_select_type_custom_field_with_options(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let (label, code) = fake(|fake| (fake.words(2), lexify(fake, "field_????")));

    get_json(app.post(route("admin.sales.rma.custom_fields.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "label": label,
            "code": code,
            "position": 1,
            "type": "select",
            "status": 1,
            "options": ["Option A", "Option B"],
            "value": ["option_a", "option_b"],
        }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "rma_custom_fields",
        json!({
            "label": label,
            "type": "select",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.custom_fields.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["label"])
        .assert_invalid(&["code"])
        .assert_invalid(&["position"])
        .assert_invalid(&["type"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_rma_custom_field_edit_page(app: Application) -> laravel::Result<()> {
    let field = text_field("field_????", 1).await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.sales.rma.custom_fields.edit", vec![field.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_custom_field(app: Application) -> laravel::Result<()> {
    let field = text_field("field_????", 1).await?;

    let admin = login_as_admin().await?;

    let label = fake(|fake| fake.words(2));

    get_json(app.post(route_with(
        "admin.sales.rma.custom_fields.update",
        vec![field.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({
        "label": label,
        "code": field.code,
        "position": 2,
        "type": "text",
        "status": 1,
    }))
    .await
    .assert_redirect();

    app.assert_database_has(
        "rma_custom_fields",
        json!({
            "id": field.id,
            "label": label,
        }),
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_custom_field(app: Application) -> laravel::Result<()> {
    let field = text_field("field_????", 1).await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with(
        "admin.sales.rma.custom_fields.delete",
        vec![field.id.into()],
    )))
    .with_session(admin_session(&admin))
    .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.custom-field.index.datagrid.delete-success", &[]),
    );

    app.assert_database_missing("rma_custom_fields", json!({ "id": field.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_custom_fields(app: Application) -> laravel::Result<()> {
    let fields = vec![text_field("f_????", 1).await?, text_field("f_????", 2).await?];

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.sales.rma.custom_fields.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": fields.iter().map(|field| field.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.custom-field.index.datagrid.delete-success", &[]),
    );

    for field in &fields {
        app.assert_database_missing("rma_custom_fields", json!({ "id": field.id }))
            .await;
    }
    Ok(())
}
