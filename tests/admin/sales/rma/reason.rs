//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA/ReasonTest.php`.

use app::models::rma::RMAReason;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::get_json;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `RMAReason::create([...])`: an active reason at the position, with a made-up title.
async fn reason_at(position: i32) -> laravel::Result<RMAReason> {
    let title = fake(|fake| fake.words(3));

    create!(RMAReason {
        title: title,
        status: true,
        position: position,
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_rma_reasons_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.rma.reasons.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.reasons.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_rma_reasons_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.rma.reasons.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_rma_reason(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|fake| fake.words(3));

    let response = get_json(app.post(route("admin.sales.rma.reasons.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "title": title,
            "status": 1,
            "position": 1,
            "resolution_type": ["refund"],
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.reasons.create.success", &[]));

    app.assert_database_has(
        "rma_reasons",
        json!({
            "title": title,
            "status": true,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.reasons.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["title"])
        .assert_invalid(&["status"])
        .assert_invalid(&["position"])
        .assert_invalid(&["resolution_type"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_rma_reason_details_for_edit(app: Application) -> laravel::Result<()> {
    let reason = reason_at(1).await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.sales.rma.reasons.edit", vec![reason.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_rma_reason(app: Application) -> laravel::Result<()> {
    let reason = reason_at(1).await?;

    let admin = login_as_admin().await?;

    let title = fake(|fake| fake.words(3));

    let response = get_json(app.put(route_with("admin.sales.rma.reasons.update", vec![reason.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "title": title,
            "status": 1,
            "position": 2,
            "resolution_type": ["exchange"],
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.reasons.edit.success", &[]));

    app.assert_database_has(
        "rma_reasons",
        json!({
            "id": reason.id,
            "title": title,
        }),
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_rma_reason(app: Application) -> laravel::Result<()> {
    let reason = reason_at(1).await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.sales.rma.reasons.delete", vec![reason.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.reasons.index.datagrid.delete-success", &[]),
    );

    app.assert_database_missing("rma_reasons", json!({ "id": reason.id }))
        .await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_rma_reasons(app: Application) -> laravel::Result<()> {
    let reasons = vec![reason_at(1).await?, reason_at(2).await?];

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.sales.rma.reasons.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": reasons.iter().map(|reason| reason.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.reasons.index.datagrid.mass-delete-success", &[]),
    );

    for reason in &reasons {
        app.assert_database_missing("rma_reasons", json!({ "id": reason.id }))
            .await;
    }
    Ok(())
}
