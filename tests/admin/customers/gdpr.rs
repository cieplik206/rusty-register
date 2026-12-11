//! Port of `packages/Webkul/Admin/tests/Feature/Customers/GDPRTest.php`.

use app::models::customer::Customer;
use app::models::gdpr::GDPRDataRequest;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::get_json;
use crate::support::{admin_session, assert_see_text, login_as_admin, route, route_with};

/// `pendingGdprRequest($type)`: a pending GDPR request of the given type, raised by a fresh customer.
async fn pending_gdpr_request(r#type: &str) -> laravel::Result<GDPRDataRequest> {
    let customer = Customer::factory().create().await?;

    create!(GDPRDataRequest {
        customer_id: customer.id,
        email: customer.email.clone().unwrap_or_default(),
        status: "pending",
        r#type: r#type,
        message: format!("Please {type} my data."),
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_gdpr_requests_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.customers.gdpr.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.customers.gdpr.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_gdpr_requests_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.customers.gdpr.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_gdpr_request_details(app: Application) -> laravel::Result<()> {
    let gdpr_request = pending_gdpr_request("delete").await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with("admin.customers.gdpr.edit", vec![gdpr_request.id.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("data.id", gdpr_request.id)
        .assert_json_path("data.status", "pending")
        .assert_json_path("data.type", "delete");
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_gdpr_request_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.get(route_with("admin.customers.gdpr.edit", vec![999999.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_a_gdpr_request_status(app: Application) -> laravel::Result<()> {
    let gdpr_request = pending_gdpr_request("delete").await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route_with("admin.customers.gdpr.update", vec![gdpr_request.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({ "status": "completed" }))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.customers.gdpr.index.update-success", &[]));

    app.assert_database_has(
        "gdpr_data_request",
        json!({
            "id": gdpr_request.id,
            "status": "completed",
        }),
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_gdpr_request(app: Application) -> laravel::Result<()> {
    let gdpr_request = pending_gdpr_request("update").await?;

    let admin = login_as_admin().await?;

    get_json(app.delete(route_with("admin.customers.gdpr.delete", vec![gdpr_request.id.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.customers.gdpr.index.delete-success", &[]));

    app.assert_database_missing("gdpr_data_request", json!({ "id": gdpr_request.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_gdpr_request_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.delete(route_with("admin.customers.gdpr.delete", vec![999999.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}
