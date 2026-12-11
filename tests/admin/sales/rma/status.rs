//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA/StatusTest.php`.

use app::models::rma::RMAStatus;
use app::support::translator::trans;
use laravel::model::{Faker, create};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::get_json;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `fake()->unique()->words(3, true)`: three words, none of which the run has handed out before.
fn unique_title(fake: &mut Faker) -> String {
    [fake.unique().word(), fake.unique().word(), fake.unique().word()].join(" ")
}

/// `RMAStatus::create(['title' => ..., 'status' => true])`: an active status with a unique title.
async fn active_status() -> laravel::Result<RMAStatus> {
    let title = fake(unique_title);

    create!(RMAStatus {
        title: title,
        status: true,
    })
    .await
}

/// `RMAStatus::create([..., 'default' => 0])`: an active status that is not the default one.
async fn non_default_status() -> laravel::Result<RMAStatus> {
    let title = fake(unique_title);

    create!(RMAStatus {
        title: title,
        status: true,
        default: 0,
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_rma_statuses_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.rma.statuses.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rma-status.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_rma_statuses_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.rma.statuses.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_rma_status(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(unique_title);

    let response = get_json(app.post(route("admin.sales.rma.statuses.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "title": title,
            "status": 1,
            "color": "#ff0000",
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rma-status.create.success", &[]));

    app.assert_database_has("rma_statuses", json!({ "title": title })).await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.statuses.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title"])
        .assert_invalid(&["status"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_rma_status_details_for_edit(app: Application) -> laravel::Result<()> {
    let status = active_status().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.sales.rma.statuses.edit", vec![status.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_rma_status(app: Application) -> laravel::Result<()> {
    let status = active_status().await?;

    let admin = login_as_admin().await?;

    let title = fake(unique_title);

    let response = get_json(app.put(route_with("admin.sales.rma.statuses.update", vec![status.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "title": title,
            "status": 1,
            "color": "#00ff00",
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rma-status.edit.success", &[]));

    app.assert_database_has(
        "rma_statuses",
        json!({
            "id": status.id,
            "title": title,
        }),
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_non_default_rma_status(app: Application) -> laravel::Result<()> {
    let status = non_default_status().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.sales.rma.statuses.delete", vec![status.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.rma-status.index.datagrid.delete-success", &[]),
    );

    app.assert_database_missing("rma_statuses", json!({ "id": status.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_non_default_rma_statuses(app: Application) -> laravel::Result<()> {
    let statuses = vec![non_default_status().await?, non_default_status().await?];

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.sales.rma.statuses.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": statuses.iter().map(|status| status.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.rma.rma-status.index.datagrid.mass-delete-success",
            &[],
        ),
    );

    for status in &statuses {
        app.assert_database_missing("rma_statuses", json!({ "id": status.id }))
            .await;
    }
    Ok(())
}
