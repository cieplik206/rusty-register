//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Promotions/CatalogRuleTest.php`.
//!
//! The PHP file deletes every catalog rule after each test (`afterEach`); each Rust test runs in a
//! transaction that is rolled back, which removes them the same way.

use app::models::catalog_rule::CatalogRule;
use app::support::translator::trans;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `createCatalogRule()`: a catalog rule offered on the default channel to the three seeded
/// customer groups.
async fn create_catalog_rule() -> laravel::Result<CatalogRule> {
    let rule = CatalogRule::factory().create().await?;

    rule.channels().sync([1u32]).await?;
    rule.customer_groups().sync([1u32, 2, 3]).await?;

    Ok(rule)
}

// Index

#[laravel::test]
async fn should_return_the_catalog_rule_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.promotions.catalog_rules.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.index.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.index.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_catalog_rule_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.promotions.catalog_rules.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Create

#[laravel::test]
async fn should_return_the_catalog_rule_create_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.promotions.catalog_rules.create"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.create.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.queue-note", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_catalog_rule(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));
    let description = fake(|f| f.sentence());

    app.post(route("admin.marketing.promotions.catalog_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "description": description,
            "channels": [1],
            "customer_groups": [1, 2, 3],
            "status": 1,
            "action_type": "by_percent",
            "discount_amount": 10,
            "starts_from": "",
            "ends_till": "",
        }))
        .await
        .assert_redirect_to(route("admin.marketing.promotions.catalog_rules.index"));

    app.assert_database_has(
        "catalog_rules",
        json!({
            "name": name,
            "description": description,
            "action_type": "by_percent",
            "discount_amount": 10,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.promotions.catalog_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["channels"])
        .assert_invalid(&["customer_groups"])
        .assert_invalid(&["action_type"])
        .assert_invalid(&["discount_amount"]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_catalog_rule_edit_page(app: Application) -> laravel::Result<()> {
    let catalog_rule = create_catalog_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.marketing.promotions.catalog_rules.edit",
            vec![catalog_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.edit.title", &[]),
    );
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.queue-note", &[]),
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_catalog_rule(app: Application) -> laravel::Result<()> {
    let catalog_rule = create_catalog_rule().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.words(3));

    app.put(route_with(
        "admin.marketing.promotions.catalog_rules.update",
        vec![catalog_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": name,
        "description": catalog_rule.description,
        "channels": [1],
        "customer_groups": [1, 2, 3],
        "action_type": "by_fixed",
        "discount_amount": 25,
        "starts_from": "",
        "ends_till": "",
    }))
    .await
    .assert_redirect_to(route("admin.marketing.promotions.catalog_rules.index"));

    app.assert_database_has(
        "catalog_rules",
        json!({
            "id": catalog_rule.id,
            "name": name,
            "action_type": "by_fixed",
            "discount_amount": 25,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_persist_boolean_fields_when_storing_a_catalog_rule(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(route("admin.marketing.promotions.catalog_rules.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": fake(|f| f.words(3)),
            "channels": [1],
            "customer_groups": [1, 2, 3],
            "action_type": "by_percent",
            "discount_amount": 10,
            "status": 1,
            "end_other_rules": 1,
            "starts_from": "",
            "ends_till": "",
        }))
        .await
        .assert_redirect_to(route("admin.marketing.promotions.catalog_rules.index"));

    let catalog_rule = CatalogRule::query()
        .order_by(CatalogRule::id.desc())
        .first()
        .await?
        .expect("a catalog rule was stored");

    assert!(catalog_rule.status);
    assert!(catalog_rule.end_other_rules);
    Ok(())
}

#[laravel::test]
async fn should_persist_disabled_boolean_fields_when_updating_a_catalog_rule(app: Application) -> laravel::Result<()> {
    let mut catalog_rule = create_catalog_rule().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.promotions.catalog_rules.update",
        vec![catalog_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": catalog_rule.name,
        "channels": [1],
        "customer_groups": [1, 2, 3],
        "action_type": "by_percent",
        "discount_amount": 10,
        "status": 0,
        "end_other_rules": 0,
        "starts_from": "",
        "ends_till": "",
    }))
    .await
    .assert_redirect_to(route("admin.marketing.promotions.catalog_rules.index"));

    catalog_rule.refresh().await?;

    assert!(!catalog_rule.status);
    assert!(!catalog_rule.end_other_rules);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let catalog_rule = create_catalog_rule().await?;

    let admin = login_as_admin().await?;

    app.put(route_with(
        "admin.marketing.promotions.catalog_rules.update",
        vec![catalog_rule.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["name"])
    .assert_invalid(&["channels"])
    .assert_invalid(&["customer_groups"])
    .assert_invalid(&["action_type"])
    .assert_invalid(&["discount_amount"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_catalog_rule(app: Application) -> laravel::Result<()> {
    let catalog_rule = create_catalog_rule().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.promotions.catalog_rules.delete",
            vec![catalog_rule.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.promotions.catalog-rules.delete-success", &[]),
    );

    app.assert_database_missing("catalog_rules", json!({ "id": catalog_rule.id }))
        .await;
    Ok(())
}
