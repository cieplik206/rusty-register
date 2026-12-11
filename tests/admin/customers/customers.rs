//! Port of `packages/Webkul/Admin/tests/Feature/Customers/CustomersTest.php`.

use app::admin::mail::NewCustomerNotification;
use app::models::customer::Customer;
use app::models::product::ProductReview;
use app::models::sales::Order;
use app::shop::mail::NoteNotification;
use app::support::faker::safe_email;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{datagrid, get_json, params};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::{create_simple_product, default_channel};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with, set_config};

// Index

#[laravel::test]
async fn should_return_the_customers_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.customers.customers.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.customers.customers.index.title", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.customers.customers.index.create.create-btn", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_return_customer_listing_via_datagrid(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    datagrid(app.get(route_with(
        "admin.customers.customers.index",
        params(json!({ "filters": { "customer_id": [customer.id] } })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_count_at("records", 1)
    .assert_json_path("records.0.customer_id", customer.id)
    .assert_json_path("records.0.email", &customer.email);
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_customers_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.customers.customers.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_customer_view_page(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.customers.customers.view", vec![customer.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &customer.first_name);
    assert_see_text(&response, &customer.last_name);
    assert_see_text(&response, customer.email.as_deref().unwrap_or_default());
    assert_see_text(&response, &trans("admin::app.customers.customers.view.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_return_404_for_a_non_existent_customer_view_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route_with("admin.customers.customers.view", vec![99999.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_point_the_action_of_a_review_on_the_customer_reviews_tab_at_the_product_it_was_written_about(
    app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let product = create_simple_product(json!({})).await?;

    let review = create!(ProductReview::factory() {
        product_id: product.id,
        customer_id: customer.id as i32,
        name: customer.first_name.clone(),
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = datagrid(app.get(route_with(
        "admin.customers.customers.view",
        params(json!({
            "id": customer.id,
            "type": "reviews",
            "filters": { "product_review_id": [review.id] },
        })),
    )))
    .with_session(admin_session(&admin))
    .await;

    response.assert_ok().assert_json_count_at("records", 1);

    let actions = response.json()["records"][0]["actions"].clone();
    let urls: Vec<Value> = actions
        .as_array()
        .map(|actions| actions.iter().map(|action| action["url"].clone()).collect())
        .unwrap_or_default();

    assert_eq!(
        urls,
        vec![json!(route_with(
            "admin.catalog.products.edit",
            vec![product.id.into()]
        ))]
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_create_a_new_customer(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let (first_name, last_name, gender, email) = fake(|fake| {
        (
            fake.first_name(),
            fake.last_name(),
            fake.pick(&["male", "female", "other"]).to_string(),
            safe_email(fake),
        )
    });

    let data = json!({
        "first_name": first_name,
        "last_name": last_name,
        "gender": gender,
        "email": email,
        "channel_id": default_channel().await?.id,
    });

    let response = get_json(app.post(route("admin.customers.customers.store")))
        .with_session(admin_session(&admin))
        .json(data.clone())
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.customers.index.create.create-success", &[]),
    );

    app.assert_database_has(
        "customers",
        json!({
            "first_name": data["first_name"],
            "last_name": data["last_name"],
            "gender": data["gender"],
            "email": data["email"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_create_a_customer_and_send_notification_email(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.customer_account_credentials",
        json!(1),
    )])
    .await?;

    let admin = login_as_admin().await?;

    let (first_name, last_name, email) = fake(|fake| (fake.first_name(), fake.last_name(), safe_email(fake)));

    get_json(app.post(route("admin.customers.customers.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "first_name": first_name,
            "last_name": last_name,
            "gender": "male",
            "email": email,
            "channel_id": default_channel().await?.id,
        }))
        .await
        .assert_ok();

    mail.assert_queued::<NewCustomerNotification>();
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.customers.customers.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"])
        .assert_invalid(&["gender"])
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_email_already_exists_on_store(app: Application) -> laravel::Result<()> {
    let existing = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    let (first_name, last_name) = fake(|fake| (fake.first_name(), fake.last_name()));

    get_json(app.post(route("admin.customers.customers.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "first_name": first_name,
            "last_name": last_name,
            "gender": "male",
            "email": existing.email,
            "channel_id": existing.channel_id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_email_name_or_phone_longer_than_the_customer_record_holds_rather_than_cutting_it_short(
    app: Application,
) -> laravel::Result<()> {
    let email = format!("{}@example.com", "x".repeat(244));

    let admin = login_as_admin().await?;

    let last_name = fake(|fake| fake.last_name());

    get_json(app.post(route("admin.customers.customers.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "first_name": "a".repeat(256),
            "last_name": last_name,
            "gender": "male",
            "email": email,
            "phone": format!("9{}", "8".repeat(255)),
            "channel_id": default_channel().await?.id,
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["email"])
        .assert_invalid(&["phone"]);

    assert_eq!(email.len(), 256);
    assert!(
        !Customer::query()
            .filter(Customer::email.like(format!("{}%", "x".repeat(244))))
            .exists()
            .await?
    );
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_customer(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    let email = fake(safe_email);

    let data = json!({
        "first_name": "Updated First",
        "last_name": "Updated Last",
        "gender": customer.gender,
        "email": email,
    });

    get_json(app.put(route_with("admin.customers.customers.update", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(data.clone())
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.customers.customers.update-success", &[]));

    app.assert_database_has(
        "customers",
        json!({
            "id": customer.id,
            "first_name": "Updated First",
            "last_name": "Updated Last",
            "email": data["email"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route_with("admin.customers.customers.update", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["first_name"])
        .assert_invalid(&["last_name"])
        .assert_invalid(&["gender"])
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_email_longer_than_the_customer_record_holds_and_keep_the_one_it_has(
    app: Application,
) -> laravel::Result<()> {
    let mut customer = Customer::factory().create().await?;

    let email = customer.email.clone();

    let admin = login_as_admin().await?;

    get_json(app.put(route_with("admin.customers.customers.update", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "first_name": customer.first_name,
            "last_name": customer.last_name,
            "gender": customer.gender,
            "email": format!("{}@example.com", "x".repeat(244)),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);

    customer.refresh().await?;
    assert_eq!(customer.email, email);
    Ok(())
}

// Search

#[laravel::test]
async fn should_search_customers_by_name(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with(
        "admin.customers.customers.search",
        params(json!({ "query": customer.first_name })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", customer.id)
    .assert_json_path("data.0.email", &customer.email);
    Ok(())
}

// Login as Customer

#[laravel::test]
async fn should_login_as_customer_from_the_admin_panel(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.customers.customers.login_as_customer",
        vec![customer.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_redirect_to(route("shop.customers.account.profile.index"));
    Ok(())
}

// Notes

#[laravel::test]
async fn should_store_a_note_for_a_customer(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    let note = "This is a test admin note.";

    get_json(app.post(route_with("admin.customer.note.store", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({ "note": note }))
        .await
        .assert_redirect_to(route_with("admin.customers.customers.view", vec![customer.id.into()]));

    app.assert_database_has(
        "customer_notes",
        json!({
            "customer_id": customer.id,
            "note": note,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_note_and_send_email_notification_to_the_customer(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customer.note.store", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "note": "Note with notification.",
            "customer_notified": 1,
        }))
        .await
        .assert_redirect_to(route_with("admin.customers.customers.view", vec![customer.id.into()]));

    mail.assert_queued::<NoteNotification>();
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_note_is_missing(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customer.note.store", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["note"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_specific_customer(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customers.customers.delete", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_redirect_to(route("admin.customers.customers.index"))
        .assert_session_has("success", trans("admin::app.customers.customers.delete-success", &[]));

    app.assert_database_missing("customers", json!({ "id": customer.id }))
        .await;
    Ok(())
}

async fn should_refuse_to_delete_a_customer_who_has_a_status_order(
    app: Application,
    status: &str,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    create_order(
        json!({ "status": status }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customers.customers.delete", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_redirect_to(route("admin.customers.customers.index"))
        .assert_session_has(
            "error",
            trans("admin::app.customers.customers.delete-pending-order-error", &[]),
        );

    app.assert_database_has("customers", json!({ "id": customer.id })).await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_to_delete_a_customer_who_has_a_status_order__dataset_pending(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_to_delete_a_customer_who_has_a_status_order(app, Order::STATUS_PENDING).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_to_delete_a_customer_who_has_a_status_order__dataset_processing(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_to_delete_a_customer_who_has_a_status_order(app, Order::STATUS_PROCESSING).await
}

#[laravel::test]
async fn should_delete_a_customer_whose_orders_are_all_closed(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    create_order(
        json!({ "status": Order::STATUS_COMPLETED }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customers.customers.delete", vec![customer.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_redirect_to(route("admin.customers.customers.index"))
        .assert_session_has("success", trans("admin::app.customers.customers.delete-success", &[]));

    app.assert_database_missing("customers", json!({ "id": customer.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_return_404_when_deleting_a_customer_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.customers.customers.delete", vec![999999.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}

// Mass Update

#[laravel::test]
async fn should_mass_update_customer_status_to_active(app: Application) -> laravel::Result<()> {
    let customers = Customer::factory()
        .count(2)
        .sequence(|customer, _, _| customer.status(0))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.mass_update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": customers.iter().map(|customer| customer.id).collect::<Vec<_>>(),
            "value": 1,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.customers.index.datagrid.update-success", &[]),
    );

    for customer in &customers {
        app.assert_database_has(
            "customers",
            json!({
                "id": customer.id,
                "status": 1,
            }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_mass_update_customer_status_to_inactive(app: Application) -> laravel::Result<()> {
    let customers = Customer::factory()
        .count(2)
        .sequence(|customer, _, _| customer.status(1))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.mass_update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": customers.iter().map(|customer| customer.id).collect::<Vec<_>>(),
            "value": 0,
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.customers.index.datagrid.update-success", &[]),
    );

    for customer in &customers {
        app.assert_database_has(
            "customers",
            json!({
                "id": customer.id,
                "status": 0,
            }),
        )
        .await;
    }
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_customers(app: Application) -> laravel::Result<()> {
    let customers = Customer::factory().count(2).create().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": customers.iter().map(|customer| customer.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.customers.index.datagrid.delete-success", &[]),
    );

    for customer in &customers {
        app.assert_database_missing("customers", json!({ "id": customer.id }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_refuse_the_whole_mass_delete_when_any_customer_has_a_pending_order(
    app: Application,
) -> laravel::Result<()> {
    let free = Customer::factory().create().await?;

    let busy = Customer::factory().create().await?;

    create_order(
        json!({ "status": Order::STATUS_PENDING }),
        vec![OrderItemEntry::default()],
        Some(busy.clone()),
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.customers.customers.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({ "indices": [free.id, busy.id] }))
        .await
        .assert_server_error()
        .assert_json_path(
            "message",
            trans("admin::app.customers.customers.index.datagrid.order-pending", &[]),
        );

    app.assert_database_has("customers", json!({ "id": free.id })).await;

    app.assert_database_has("customers", json!({ "id": busy.id })).await;
    Ok(())
}

#[laravel::test]
async fn should_fail_mass_delete_validation_when_indices_are_missing(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_unprocessable().assert_invalid(&["indices"]);
    Ok(())
}
