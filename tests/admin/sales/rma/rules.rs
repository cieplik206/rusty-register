//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA/RulesTest.php`.

use app::models::rma::RMARule;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::get_json;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `RMARule::create([...])`: an active rule with a made-up name and description.
async fn active_rule() -> laravel::Result<RMARule> {
    let (name, description) = fake(|fake| (fake.words(3), fake.sentence()));

    create!(RMARule {
        name: name,
        description: description,
        status: true,
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_rma_rules_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.rma.rules.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rules.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_rma_rules_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.rma.rules.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_rma_rule(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let (name, description) = fake(|fake| (fake.words(3), fake.sentence()));

    let response = get_json(app.post(route("admin.sales.rma.rules.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "description": description,
            "status": 1,
            "return_period": 30,
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rules.create.success", &[]));

    app.assert_database_has(
        "rma_rules",
        json!({
            "name": name,
            "status": true,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.rules.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["status"])
        .assert_invalid(&["description"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_rma_rule_details_for_edit(app: Application) -> laravel::Result<()> {
    let rule = active_rule().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.sales.rma.rules.edit", vec![rule.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_rma_rule(app: Application) -> laravel::Result<()> {
    let rule = active_rule().await?;

    let admin = login_as_admin().await?;

    let (name, description) = fake(|fake| (fake.words(3), fake.sentence()));

    let response = get_json(app.put(route_with("admin.sales.rma.rules.update", vec![rule.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "description": description,
            "status": 1,
            "return_period": 15,
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.rma.rules.edit.success", &[]));

    app.assert_database_has(
        "rma_rules",
        json!({
            "id": rule.id,
            "name": name,
        }),
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_an_rma_rule(app: Application) -> laravel::Result<()> {
    let rule = active_rule().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.sales.rma.rules.delete", vec![rule.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.rules.index.datagrid.delete-success", &[]),
    );

    app.assert_database_missing("rma_rules", json!({ "id": rule.id })).await;
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_rma_rules(app: Application) -> laravel::Result<()> {
    let rules = vec![active_rule().await?, active_rule().await?];

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.sales.rma.rules.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": rules.iter().map(|rule| rule.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.sales.rma.rules.index.datagrid.mass-delete-success", &[]),
    );

    for rule in &rules {
        app.assert_database_missing("rma_rules", json!({ "id": rule.id })).await;
    }
    Ok(())
}
