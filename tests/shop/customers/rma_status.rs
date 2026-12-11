//! Port of `packages/Webkul/Shop/tests/Feature/Customers/RMAStatusTest.php`.

use app::models::customer::Customer;
use app::models::rma::{RMA, RMACustomField, RMACustomFieldOption, RMAItem};
use app::models::sales::Order;
use app::rma::enums::DefaultRmaStatus;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::shop::Shopper;
use crate::support::{route, route_with};

/// `createRmaForCustomer($customer, $status, $orderStatus)`: an RMA owned by the given customer in
/// the given status. PHP defaults the order status to pending.
async fn create_rma_for_customer(
    customer: &Customer,
    status: DefaultRmaStatus,
    order_status: &str,
) -> laravel::Result<RMA> {
    let order = create_order(
        json!({ "status": order_status }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;

    create!(RMA {
        order_id: order.id,
        rma_status_id: Some(status.value()),
    })
    .await
}

/// `post(route('shop.customers.account.rma.update_status', $rma->id), ['close_rma' => 1])`.
async fn close(shopper: &Shopper, rma: &RMA) -> TestResponse {
    shopper
        .send(
            shopper
                .post(route_with(
                    "shop.customers.account.rma.update_status",
                    vec![rma.id.into()],
                ))
                .form(json!({ "close_rma": 1 })),
        )
        .await
}

/// `$rma->refresh()->rma_status_id`.
async fn refreshed_status(rma: &mut RMA) -> laravel::Result<Option<u32>> {
    rma.refresh().await?;

    Ok(rma.rma_status_id)
}

// Closing

#[laravel::test]
async fn should_close_a_pending_rma_request(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Pending, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    close(&shopper, &rma).await.assert_redirect();

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Solved.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_close_an_rma_request_that_is_already_solved(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Solved, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    close(&shopper, &rma)
        .await
        .assert_session_has("error", trans("shop::app.rma.response.close-not-allowed", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Solved.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_close_an_rma_request_whose_package_has_been_received(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::ReceivedPackage, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    close(&shopper, &rma)
        .await
        .assert_session_has("error", trans("shop::app.rma.response.close-not-allowed", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::ReceivedPackage.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_close_an_rma_request_that_has_been_declined(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Declined, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    close(&shopper, &rma)
        .await
        .assert_session_has("error", trans("shop::app.rma.response.close-not-allowed", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Declined.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_close_an_rma_request_belonging_to_a_canceled_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Pending, Order::STATUS_CANCELED).await?;

    shopper.login_as_customer(Some(customer)).await?;

    close(&shopper, &rma)
        .await
        .assert_session_has("error", trans("shop::app.rma.response.close-not-allowed", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Pending.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_close_an_rma_request_belonging_to_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let mut rma = create_rma_for_customer(
        &Customer::factory().create().await?,
        DefaultRmaStatus::Pending,
        Order::STATUS_PENDING,
    )
    .await?;

    shopper.login_as_customer(None).await?;

    close(&shopper, &rma).await.assert_not_found();

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Pending.value())
    );
    Ok(())
}

// Cancelling

#[laravel::test]
async fn should_cancel_a_pending_rma_request(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Pending, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route_with("shop.customers.account.rma.cancel", vec![rma.id.into()]),
            json!({}),
        )
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.rma.response.cancel-success", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Canceled.value())
    );
    Ok(())
}

#[laravel::test]
async fn should_not_cancel_an_rma_request_that_is_already_solved(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let mut rma = create_rma_for_customer(&customer, DefaultRmaStatus::Solved, Order::STATUS_PENDING).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route_with("shop.customers.account.rma.cancel", vec![rma.id.into()]),
            json!({}),
        )
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.rma.response.cancel-not-allowed", &[]));

    assert_eq!(
        refreshed_status(&mut rma).await?,
        Some(DefaultRmaStatus::Solved.value())
    );
    Ok(())
}

// Listing Actions

/// `get(route('shop.customers.account.rma.index'), ['X-Requested-With' => 'XMLHttpRequest'])`,
/// asserted OK: the URLs of the actions the listing offers for the RMA.
async fn listed_action_urls(shopper: &Shopper, rma: &RMA) -> Vec<String> {
    let response = shopper
        .send(
            shopper
                .get(route("shop.customers.account.rma.index"))
                .header("X-Requested-With", "XMLHttpRequest"),
        )
        .await;
    response.assert_ok();

    let records = response.json()["records"].clone();

    let record = records
        .as_array()
        .and_then(|records| {
            records
                .iter()
                .find(|record| record["id"].as_u64() == Some(u64::from(rma.id)))
        })
        .cloned()
        .unwrap_or(Value::Null);

    record["actions"]
        .as_array()
        .map(|actions| {
            actions
                .iter()
                .filter_map(|action| action["url"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

#[laravel::test]
async fn should_offer_the_cancel_action_for_a_pending_rma_request(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let rma = create_rma_for_customer(&customer, DefaultRmaStatus::Pending, Order::STATUS_PENDING).await?;

    create!(RMAItem {
        rma_id: Some(rma.id),
        quantity: 1u32,
    })
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    let urls = listed_action_urls(&shopper, &rma).await;

    assert!(urls.contains(&route_with("shop.customers.account.rma.cancel", vec![rma.id.into()])));
    Ok(())
}

#[laravel::test]
async fn should_not_offer_the_cancel_action_for_a_solved_rma_request(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let rma = create_rma_for_customer(&customer, DefaultRmaStatus::Solved, Order::STATUS_PENDING).await?;

    create!(RMAItem {
        rma_id: Some(rma.id),
        quantity: 1u32,
    })
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    let urls = listed_action_urls(&shopper, &rma).await;

    assert!(!urls.contains(&route_with("shop.customers.account.rma.cancel", vec![rma.id.into()])));
    Ok(())
}

#[laravel::test]
async fn should_render_the_return_request_form_with_a_multiselect_custom_field(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    let field = create!(RMACustomField {
        label: "Colours",
        code: "colours",
        position: 1,
        r#type: "multiselect",
        is_required: true,
        status: true,
    })
    .await?;

    for value in ["red", "blue"] {
        create!(RMACustomFieldOption {
            rma_custom_field_id: field.id,
            name: value,
            value: value,
        })
        .await?;
    }

    let response = shopper
        .send(shopper.get(route("shop.customers.account.rma.create")))
        .await;

    response.assert_ok();
    assert!(response.text().contains(&format!("customAttributes[{}][]", field.id)));
    Ok(())
}
