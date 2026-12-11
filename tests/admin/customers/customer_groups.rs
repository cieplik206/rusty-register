//! Port of `packages/Webkul/Admin/tests/Feature/Customers/CustomerGroupsTest.php`.

use app::events::{
    CustomerGroupCreated, CustomerGroupCreating, CustomerGroupDeleted, CustomerGroupDeleting, CustomerGroupUpdated,
    CustomerGroupUpdating,
};
use app::models::customer::{Customer, CustomerGroup};
use app::support::faker::lexify;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{datagrid, get_json};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Index

#[laravel::test]
async fn should_return_the_customer_groups_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.customers.groups.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.customers.groups.index.title", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.customers.groups.index.create.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_return_customer_groups_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    let group = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    datagrid(app.get(route("admin.customers.groups.index")))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("records.0.id", group.id)
        .assert_json_path("records.0.code", &group.code);
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_customer_groups_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.customers.groups.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_new_customer_group(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let (code, name) = fake(|fake| (lexify(fake, "group_??????????"), fake.name()));

    let response = get_json(app.post(route("admin.customers.groups.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": name,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.groups.index.create.success", &[]),
    );

    app.assert_database_has(
        "customer_groups",
        json!({
            "code": code,
            "name": name,
            "is_user_defined": true,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.customers.groups.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_starts_with_a_number(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.customers.groups.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": "123invalid",
            "name": "Invalid Code Group",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_already_exists_on_store(app: Application) -> laravel::Result<()> {
    let existing = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.customers.groups.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": existing.code,
            "name": "Duplicate Code",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_storing_a_customer_group(app: Application) -> laravel::Result<()> {
    let events = laravel::event::fake();

    let admin = login_as_admin().await?;

    let (code, name) = fake(|fake| (lexify(fake, "group_??????????"), fake.name()));

    get_json(app.post(route("admin.customers.groups.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": code,
            "name": name,
        }))
        .await
        .assert_ok();

    events.assert_dispatched::<CustomerGroupCreating>();
    events.assert_dispatched::<CustomerGroupCreated>();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_customer_group(app: Application) -> laravel::Result<()> {
    let group = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.put(route("admin.customers.groups.update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": group.id,
            "code": group.code,
            "name": "Updated Group Name",
        }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.customers.groups.index.edit.success", &[]));

    app.assert_database_has(
        "customer_groups",
        json!({
            "id": group.id,
            "name": "Updated Group Name",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let group = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route("admin.customers.groups.update")))
        .with_session(admin_session(&admin))
        .json(json!({ "id": group.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"]);
    Ok(())
}

#[laravel::test]
async fn should_allow_updating_a_group_with_its_own_code(app: Application) -> laravel::Result<()> {
    let group = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route("admin.customers.groups.update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": group.id,
            "code": group.code,
            "name": group.name,
        }))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_code_conflicts_with_another_group_on_update(
    app: Application,
) -> laravel::Result<()> {
    let group_a = CustomerGroup::factory().create().await?;
    let group_b = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route("admin.customers.groups.update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": group_b.id,
            "code": group_a.code,
            "name": "Conflict",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_updating_a_customer_group(app: Application) -> laravel::Result<()> {
    let events = laravel::event::fake();

    let group = CustomerGroup::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route("admin.customers.groups.update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": group.id,
            "code": group.code,
            "name": "Updated",
        }))
        .await
        .assert_ok();

    events.assert_dispatched::<CustomerGroupUpdating>();
    events.assert_dispatched::<CustomerGroupUpdated>();
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_a_user_defined_customer_group(app: Application) -> laravel::Result<()> {
    let group = create!(CustomerGroup::factory() { is_user_defined: true }).await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.customers.groups.delete", vec![group.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.groups.index.edit.delete-success", &[]),
    );

    app.assert_database_missing("customer_groups", json!({ "id": group.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_default_customer_group(app: Application) -> laravel::Result<()> {
    let group = create!(CustomerGroup::factory() { is_user_defined: false }).await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.customers.groups.delete", vec![group.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_bad_request();
    assert_see_text(
        &response,
        &trans("admin::app.customers.groups.index.edit.group-default", &[]),
    );

    app.assert_database_has("customer_groups", json!({ "id": group.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_delete_a_customer_group_with_associated_customers(app: Application) -> laravel::Result<()> {
    let group = create!(CustomerGroup::factory() { is_user_defined: true }).await?;

    create!(Customer::factory() { customer_group_id: group.id }).await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with("admin.customers.groups.delete", vec![group.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_bad_request();
    assert_see_text(&response, &trans("admin::app.customers.groups.customer-associate", &[]));

    app.assert_database_has("customer_groups", json!({ "id": group.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_deleting_a_customer_group(app: Application) -> laravel::Result<()> {
    let events = laravel::event::fake();

    let group = create!(CustomerGroup::factory() { is_user_defined: true }).await?;

    let admin = login_as_admin().await?;

    get_json(app.delete(route_with("admin.customers.groups.delete", vec![group.id.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();

    events.assert_dispatched::<CustomerGroupDeleting>();
    events.assert_dispatched::<CustomerGroupDeleted>();
    Ok(())
}
