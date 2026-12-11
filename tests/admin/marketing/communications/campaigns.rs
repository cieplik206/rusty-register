//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Communications/CampaignsTest.php`.

use app::models::marketing::{Campaign, Event, Template};
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_campaign_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.campaigns.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.campaigns.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.campaigns.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_campaign_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.communications.campaigns.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_campaign_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.campaigns.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.campaigns.create.title", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_campaign(app: Application) -> laravel::Result<()> {
    let template = Template::factory().create().await?;
    let event = Event::factory().create().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));
    let subject = fake(|f| f.sentence());

    app.post(route("admin.marketing.communications.campaigns.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "subject": subject,
            "marketing_template_id": template.id,
            "marketing_event_id": event.id,
            "channel_id": 1,
            "customer_group_id": fake(|f| f.number(1u32..=3)),
        }))
        .await
        .assert_redirect_to(route("admin.marketing.communications.campaigns.index"));

    app.assert_database_has(
        "marketing_campaigns",
        json!({
            "name": name,
            "subject": subject,
            "marketing_template_id": template.id,
            "marketing_event_id": event.id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.communications.campaigns.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["subject"])
        .assert_invalid(&["marketing_template_id"])
        .assert_invalid(&["marketing_event_id"])
        .assert_invalid(&["channel_id"])
        .assert_invalid(&["customer_group_id"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_status_is_invalid_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.communications.campaigns.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "status": fake(|f| f.word()) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["status"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_campaign_edit_page(app: Application) -> laravel::Result<()> {
    let campaign = Campaign::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.marketing.communications.campaigns.edit",
            vec![campaign.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.campaigns.edit.title", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_campaign(app: Application) -> laravel::Result<()> {
    let campaign = Campaign::factory().create().await?;
    let event = Event::factory().create().await?;

    let admin = login_as_admin().await?;

    let subject = fake(|f| f.sentence());

    app.put(route_with(
        "admin.marketing.communications.campaigns.update",
        vec![campaign.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": campaign.name,
        "subject": subject,
        "marketing_template_id": campaign.marketing_template_id,
        "marketing_event_id": event.id,
        "channel_id": 1,
        "customer_group_id": fake(|f| f.number(1u32..=3)),
    }))
    .await
    .assert_redirect_to(route("admin.marketing.communications.campaigns.index"));

    app.assert_database_has(
        "marketing_campaigns",
        json!({
            "id": campaign.id,
            "name": campaign.name,
            "subject": subject,
            "marketing_event_id": event.id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let campaign = Campaign::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.communications.campaigns.update",
        vec![campaign.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["name"])
    .assert_invalid(&["subject"])
    .assert_invalid(&["marketing_template_id"])
    .assert_invalid(&["marketing_event_id"])
    .assert_invalid(&["channel_id"])
    .assert_invalid(&["customer_group_id"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_campaign(app: Application) -> laravel::Result<()> {
    let campaign = Campaign::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.communications.campaigns.delete",
            vec![campaign.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.campaigns.delete-success", &[]),
    );

    app.assert_database_missing("marketing_campaigns", json!({ "id": campaign.id }))
        .await;
    Ok(())
}
