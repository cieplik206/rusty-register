//! Port of `packages/Webkul/Admin/tests/Feature/Sales/Orders/ChannelScopeTest.php`.

use app::models::core::Channel;
use app::models::customer::Customer;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sales::get_json;
use crate::support::product::create_simple_product;
use crate::support::{admin_session, login_as_admin, route, route_with};

/// `postJson(route('admin.sales.cart.store'), ['customer_id' => ...])->assertOk()->json('data.id')`.
async fn store_cart(app: &Application, session: Value, customer: &Customer) -> u32 {
    let response = get_json(app.post(route("admin.sales.cart.store")))
        .with_session(session)
        .json(json!({ "customer_id": customer.id }))
        .await;

    response.assert_ok();

    let id = response.json()["data"]["id"].clone();
    id.as_u64().expect("the cart has an id") as u32
}

#[laravel::test]
async fn should_create_the_order_cart_on_the_customer_channel_rather_than_the_admin_host_channel(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = Channel::factory().create().await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let cart_id = store_cart(&app, admin_session(&admin), &customer).await;

    app.assert_database_has(
        "cart",
        json!({
            "id": cart_id,
            "channel_id": channel.id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_let_an_admin_add_a_product_belonging_to_the_customer_channel(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = Channel::factory().create().await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let product = create_simple_product(json!({})).await?;

    product.channels().sync([channel.id]).await?;

    let cart_id = store_cart(&app, admin_session(&admin), &customer).await;

    get_json(app.post(route_with("admin.sales.cart.items.store", vec![cart_id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "product_id": product.id,
            "quantity": 1,
        }))
        .await
        .assert_ok()
        .assert_json_path("data.items_count", 1);
    Ok(())
}

#[laravel::test]
async fn should_not_let_an_admin_add_a_product_outside_the_customer_channel(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = Channel::factory().create().await?;

    let customer = create!(Customer::factory() { channel_id: channel.id }).await?;

    let product = create_simple_product(json!({})).await?;

    let cart_id = store_cart(&app, admin_session(&admin), &customer).await;

    get_json(app.post(route_with("admin.sales.cart.items.store", vec![cart_id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "product_id": product.id,
            "quantity": 1,
        }))
        .await
        .assert_ok()
        .assert_json_missing_path("data.items_count");
    Ok(())
}
