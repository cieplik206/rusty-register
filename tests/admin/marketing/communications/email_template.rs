//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Communications/EmailTemplateTest.php`.

use app::models::marketing::{Campaign, Template};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `fake()->randomElement(['active', 'inactive', 'draft'])`.
fn template_status() -> &'static str {
    fake(|f| *f.pick(&["active", "inactive", "draft"]))
}

// Index

#[laravel::test]
async fn should_return_the_email_template_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.email_templates.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.templates.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.templates.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_email_template_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.communications.email_templates.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_email_template_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.email_templates.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.templates.create.title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_email_template(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));
    let status = template_status();

    app.post(route("admin.marketing.communications.email_templates.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "status": status,
            "content": fake(|f| f.sentence()),
        }))
        .await
        .assert_redirect_to(route("admin.marketing.communications.email_templates.index"));

    app.assert_database_has("marketing_templates", json!({ "name": name, "status": status }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.communications.email_templates.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["status"])
        .assert_invalid(&["content"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_status_is_invalid_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.communications.email_templates.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": fake(|f| f.words(3)),
            "status": "invalid_status",
            "content": fake(|f| f.sentence()),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["status"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_email_template_edit_page(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.marketing.communications.email_templates.edit",
            vec![template.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.templates.edit.title", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_email_template(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;

    let admin = login_as_admin().await?;

    let status = template_status();

    app.put(route_with(
        "admin.marketing.communications.email_templates.update",
        vec![template.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": template.name,
        "status": status,
        "content": fake(|f| f.sentence()),
    }))
    .await
    .assert_redirect_to(route("admin.marketing.communications.email_templates.index"));

    app.assert_database_has(
        "marketing_templates",
        json!({ "id": template.id, "name": template.name, "status": status }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.communications.email_templates.update",
        vec![template.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["name"])
    .assert_invalid(&["status"])
    .assert_invalid(&["content"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_email_template(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.communications.email_templates.delete",
            vec![template.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.templates.delete-success", &[]),
    );

    app.assert_database_missing("marketing_templates", json!({ "id": template.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_delete_an_email_template_a_campaign_is_using(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;

    create!(Campaign::factory() { email_template: &template }).await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.marketing.communications.email_templates.delete",
        vec![template.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_bad_request()
    .assert_json_path(
        "message",
        trans("admin::app.marketing.communications.templates.campaign-associate", &[]),
    );

    app.assert_database_has("marketing_templates", json!({ "id": template.id }))
        .await;
    Ok(())
}
