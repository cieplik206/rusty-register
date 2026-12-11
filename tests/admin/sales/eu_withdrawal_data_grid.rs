//! Port of `packages/Webkul/Admin/tests/Feature/Sales/EUWithdrawalDataGridTest.php`.

use app::models::eu_withdrawal::Withdrawal;
use app::models::user::Admin;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{datagrid, params};
use crate::support::order::{OrderItemEntry, create_guest_order};
use crate::support::{admin_session, login_as_admin, merge, route_with};

/// `uniqueWithdrawalEmail()`: an email address no other withdrawal or order in the database
/// carries.
fn unique_withdrawal_email() -> String {
    format!("{}@example.test", laravel::str::random(16).to_lowercase())
}

/// The attributes of the withdrawal `makeWithdrawal` creates, each one overridable.
#[derive(Default)]
struct WithdrawalAttributes {
    customer_email: Option<String>,
    status: Option<&'static str>,
    order: Value,
}

/// `makeWithdrawal($attributes)`: a withdrawal request for a fresh guest order, with the given
/// attributes overriding the defaults.
async fn make_withdrawal(attributes: WithdrawalAttributes) -> laravel::Result<Withdrawal> {
    let order = create_guest_order(
        merge(
            json!({
                "customer_email": unique_withdrawal_email(),
                "status": "pending",
            }),
            attributes.order,
        ),
        vec![OrderItemEntry::default()],
    )
    .await?;

    create!(Withdrawal {
        uuid: laravel::str::uuid().to_string(),
        order_id: order.id,
        customer_id: None,
        is_guest: true,
        customer_email: attributes.customer_email.unwrap_or_else(unique_withdrawal_email),
        channel_id: order.channel_id.unwrap_or_default(),
        locale: "en",
        received_at: laravel::now(),
        status: attributes.status.unwrap_or(Withdrawal::STATUS_RECEIVED),
    })
    .await
}

/// `euWithdrawalsListing($filters)`: the eu withdrawals listing narrowed by the given filters.
async fn eu_withdrawals_listing(app: &Application, admin: &Admin, filters: Value) -> TestResponse {
    datagrid(app.get(route_with(
        "admin.sales.eu_withdrawals.index",
        params(json!({ "filters": filters })),
    )))
    .with_session(admin_session(admin))
    .await
}

// Filtering

#[laravel::test]
async fn should_filter_the_eu_withdrawals_listing_by_customer_email(app: Application) -> laravel::Result<()> {
    let email = unique_withdrawal_email();

    let wanted = make_withdrawal(WithdrawalAttributes {
        customer_email: Some(email.clone()),
        ..WithdrawalAttributes::default()
    })
    .await?;

    make_withdrawal(WithdrawalAttributes::default()).await?;

    let admin = login_as_admin().await?;

    eu_withdrawals_listing(&app, &admin, json!({ "customer_email": [email] }))
        .await
        .assert_ok()
        .assert_json_path("meta.total", 1)
        .assert_json_path("records.0.uuid", &wanted.uuid);
    Ok(())
}

#[laravel::test]
async fn should_filter_the_eu_withdrawals_listing_by_status(app: Application) -> laravel::Result<()> {
    let email = unique_withdrawal_email();

    let refunded = make_withdrawal(WithdrawalAttributes {
        customer_email: Some(email.clone()),
        status: Some(Withdrawal::STATUS_REFUNDED),
        ..WithdrawalAttributes::default()
    })
    .await?;

    make_withdrawal(WithdrawalAttributes {
        customer_email: Some(email.clone()),
        status: Some(Withdrawal::STATUS_RECEIVED),
        ..WithdrawalAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    eu_withdrawals_listing(
        &app,
        &admin,
        json!({
            "customer_email": [email],
            "status": [Withdrawal::STATUS_REFUNDED],
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("meta.total", 1)
    .assert_json_path("records.0.uuid", &refunded.uuid);
    Ok(())
}

#[laravel::test]
async fn should_search_the_eu_withdrawals_listing(app: Application) -> laravel::Result<()> {
    let token = laravel::str::random(16).to_lowercase();

    let wanted = make_withdrawal(WithdrawalAttributes {
        customer_email: Some(format!("{token}@example.test")),
        ..WithdrawalAttributes::default()
    })
    .await?;

    make_withdrawal(WithdrawalAttributes::default()).await?;

    let admin = login_as_admin().await?;

    eu_withdrawals_listing(&app, &admin, json!({ "all": [token] }))
        .await
        .assert_ok()
        .assert_json_path("meta.total", 1)
        .assert_json_path("records.0.uuid", &wanted.uuid);
    Ok(())
}

#[laravel::test]
async fn should_match_the_withdrawal_customer_email_rather_than_the_one_on_its_order(
    app: Application,
) -> laravel::Result<()> {
    let order_email = unique_withdrawal_email();

    make_withdrawal(WithdrawalAttributes {
        customer_email: Some(unique_withdrawal_email()),
        order: json!({ "customer_email": order_email }),
        ..WithdrawalAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    eu_withdrawals_listing(&app, &admin, json!({ "customer_email": [order_email] }))
        .await
        .assert_ok()
        .assert_json_path("meta.total", 0);
    Ok(())
}

#[laravel::test]
async fn should_match_the_withdrawal_status_rather_than_the_one_on_its_order(app: Application) -> laravel::Result<()> {
    let email = unique_withdrawal_email();

    make_withdrawal(WithdrawalAttributes {
        customer_email: Some(email.clone()),
        status: Some(Withdrawal::STATUS_REFUNDED),
        order: json!({ "status": "pending" }),
    })
    .await?;

    let admin = login_as_admin().await?;

    eu_withdrawals_listing(
        &app,
        &admin,
        json!({
            "customer_email": [email],
            "status": ["pending"],
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("meta.total", 0);
    Ok(())
}
