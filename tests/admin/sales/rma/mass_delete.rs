//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA/MassDeleteTest.php`.

use app::models::rma::{RMACustomField, RMAReason, RMARule};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::sales::get_json;
use crate::support::{admin_session, login_as_admin, route};

/// `$staleId`: an id no record carries.
const STALE_ID: u32 = 999999;

/// `makeReason($title)`: an active return reason carrying the given title.
async fn make_reason(title: &str) -> laravel::Result<RMAReason> {
    create!(RMAReason {
        title: title,
        status: true,
        position: 1,
    })
    .await
}

/// `makeRule($name)`: an active, non-default return rule carrying the given name.
async fn make_rule(name: &str) -> laravel::Result<RMARule> {
    create!(RMARule {
        name: name,
        description: "created for a test",
        status: true,
        return_period: 7,
        default: false,
    })
    .await
}

/// `makeCustomField($code)`: an optional text custom field carrying the given code.
async fn make_custom_field(code: &str) -> laravel::Result<RMACustomField> {
    create!(RMACustomField {
        code: code,
        label: "Test Field",
        r#type: "text",
        status: true,
        is_required: false,
        position: 1,
    })
    .await
}

// Reasons

#[laravel::test]
async fn should_delete_the_reasons_that_remain_and_report_the_ones_already_gone(
    app: Application,
) -> laravel::Result<()> {
    let reason = make_reason("reason to delete").await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.reasons.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [STALE_ID, reason.id] }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.rma.reasons.index.datagrid.mass-delete-partial",
                &[("deleted", "1"), ("skipped", "1")],
            ),
        );

    assert!(RMAReason::find(reason.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_report_the_ordinary_success_message_when_every_selected_reason_exists(
    app: Application,
) -> laravel::Result<()> {
    let reasons = [make_reason("first reason").await?, make_reason("second reason").await?];
    let ids: Vec<u32> = reasons.iter().map(|reason| reason.id).collect();

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.reasons.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": ids }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.sales.rma.reasons.index.datagrid.mass-delete-success", &[]),
        );

    assert_eq!(RMAReason::query().filter(RMAReason::id.is_in(ids)).count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_not_fail_when_every_selected_reason_is_already_gone(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.reasons.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [STALE_ID, STALE_ID + 1] }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.rma.reasons.index.datagrid.mass-delete-partial",
                &[("deleted", "0"), ("skipped", "2")],
            ),
        );
    Ok(())
}

// Rules

#[laravel::test]
async fn should_delete_the_rules_that_remain_and_report_the_ones_already_gone(app: Application) -> laravel::Result<()> {
    let rule = make_rule("rule to delete").await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.rules.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [STALE_ID, rule.id] }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.rma.rules.index.datagrid.mass-delete-partial",
                &[("deleted", "1"), ("skipped", "1")],
            ),
        );

    assert!(RMARule::find(rule.id).await?.is_none());
    Ok(())
}

// Custom Fields

#[laravel::test]
async fn should_delete_the_custom_fields_that_remain_and_report_the_ones_already_gone(
    app: Application,
) -> laravel::Result<()> {
    let custom_field = make_custom_field("field_to_delete").await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.custom_fields.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [STALE_ID, custom_field.id] }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.rma.custom-field.index.datagrid.mass-delete-partial",
                &[("deleted", "1"), ("skipped", "1")],
            ),
        );

    assert!(RMACustomField::find(custom_field.id).await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_reject_a_custom_field_mass_delete_that_does_not_name_a_list_of_records(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.rma.custom_fields.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": "not-an-array" }))
        .await
        .assert_invalid(&["indices"]);
    Ok(())
}
