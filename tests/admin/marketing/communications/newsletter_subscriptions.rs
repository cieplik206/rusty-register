//! Port of `packages/Webkul/Admin/tests/Feature/Marketing/Communications/NewsletterSubscriptionsTest.php`.

use app::models::core::SubscribersList;
use app::models::customer::Customer;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, login_as_admin, route, route_with};

/// A newsletter subscription held by a subscribed customer, under the customer's email.
async fn subscribed_customer() -> laravel::Result<(Customer, SubscribersList)> {
    let customer = create!(Customer::factory() {
        subscribed_to_news_letter: true
    })
    .await?;

    let subscriber = create!(SubscribersList::factory() {
        customer_id: Some(customer.id),
        email: customer.email.clone().expect("the factory gives the customer an email"),
        is_subscribed: true,
    })
    .await?;

    Ok((customer, subscriber))
}

// Index

#[laravel::test]
async fn should_return_the_newsletter_subscription_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.marketing.communications.subscribers.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.subscribers.index.title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_newsletter_subscription_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.marketing.communications.subscribers.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_subscriber_details_as_json(app: Application) -> laravel::Result<()> {
    let subscriber = SubscribersList::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.marketing.communications.subscribers.edit",
        vec![subscriber.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.id", subscriber.id)
    .assert_json_path("data.email", &subscriber.email);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_a_subscriber_status(app: Application) -> laravel::Result<()> {
    let subscriber = create!(SubscribersList::factory() { is_subscribed: true }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .put(route("admin.marketing.communications.subscribers.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": subscriber.id, "is_subscribed": 0 }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.marketing.communications.subscribers.index.edit.success",
            &[],
        ),
    );

    app.assert_database_has(
        "subscribers_list",
        json!({ "id": subscriber.id, "is_subscribed": false }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_sync_subscription_status_with_the_customer_record(app: Application) -> laravel::Result<()> {
    let (customer, subscriber) = subscribed_customer().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.marketing.communications.subscribers.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": subscriber.id, "is_subscribed": 0 }))
        .await
        .assert_ok();

    app.assert_database_has(
        "customers",
        json!({ "id": customer.id, "subscribed_to_news_letter": false }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.put(route("admin.marketing.communications.subscribers.update"))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["id"])
        .assert_invalid(&["is_subscribed"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_id_is_missing_on_update(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.put(route("admin.marketing.communications.subscribers.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "is_subscribed": 1 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["id"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_is_subscribed_is_missing_on_update(app: Application) -> laravel::Result<()> {
    let subscriber = SubscribersList::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.marketing.communications.subscribers.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": subscriber.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["is_subscribed"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_subscriber(app: Application) -> laravel::Result<()> {
    let subscriber = SubscribersList::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with(
            "admin.marketing.communications.subscribers.delete",
            vec![subscriber.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.marketing.communications.subscribers.delete-success", &[]),
    );

    app.assert_database_missing("subscribers_list", json!({ "id": subscriber.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_unset_the_customer_newsletter_flag_on_delete(app: Application) -> laravel::Result<()> {
    let (customer, subscriber) = subscribed_customer().await?;

    let admin = login_as_admin().await?;

    app.delete(route_with(
        "admin.marketing.communications.subscribers.delete",
        vec![subscriber.id.into()],
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_ok();

    app.assert_database_has(
        "customers",
        json!({ "id": customer.id, "subscribed_to_news_letter": false }),
    )
    .await;
    Ok(())
}
