//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Communications/EventsTest.php`.

use app::models::marketing::{Campaign, Event};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `fake()->date()`: a `Y-m-d` date between the Unix epoch and now.
fn date() -> String {
    fake(|f| f.date_between(civil::date(1970, 1, 1), laravel::now())).to_string()
}

// Index

#[laravel::test]
async fn should_return_the_events_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.events.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.events.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.events.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_events_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.communications.events.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_event(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));
    let description = fake(|f| f.sentence());
    let date = date();

    let response = app
        .post(route("admin.marketing.communications.events.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "name": name, "description": description, "date": date }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.events.index.create.success", &[]),
    );

    app.assert_database_has(
        "marketing_events",
        json!({ "name": name, "description": description, "date": date }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.communications.events.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["date"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_event_details_as_json(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.marketing.communications.events.edit",
        vec![event.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_fragment(json!({ "name": event.name }));
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_event(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;

    let admin = login_as_admin().await?;

    let description = fake(|f| f.sentence());
    let date = date();

    let response = app
        .put(route("admin.marketing.communications.events.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": event.id,
            "name": event.name,
            "description": description,
            "date": date,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.events.index.edit.success", &[]),
    );

    app.assert_database_has(
        "marketing_events",
        json!({
            "id": event.id,
            "name": event.name,
            "description": description,
            "date": date,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.put(route("admin.marketing.communications.events.update"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["description"])
        .assert_invalid(&["date"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_event(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.communications.events.delete",
            vec![event.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.events.delete-success", &[]),
    );

    app.assert_database_missing("marketing_events", json!({ "id": event.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_delete_an_event_a_campaign_is_using(app: Application) -> laravel::Result<()> {
    let event = Event::factory().create().await?;

    create!(Campaign::factory() { event: &event }).await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.marketing.communications.events.delete",
        vec![event.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_bad_request()
    .assert_json_path(
        "message",
        trans("admin::app.marketing.communications.events.campaign-associate", &[]),
    );

    app.assert_database_has("marketing_events", json!({ "id": event.id }))
        .await;
    Ok(())
}
