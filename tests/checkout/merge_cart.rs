//! Port of `packages/Webkul/Checkout/tests/Feature/MergeCartTest.php`.
//!
//! `session()` is the [`CartSession`] the `Cart` facade was built over.

use app::checkout::cart::{Cart, CartSession};
use app::models::checkout::Cart as CartModel;
use app::models::customer::Customer;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;

// Merging A Guest Cart On Login

#[laravel::test]
async fn should_survive_a_session_pointing_at_a_guest_cart_that_no_longer_exists(
    _app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let gone_cart = create!(CartModel::factory() { is_guest: true }).await?;

    let session = CartSession::default();
    session.put("cart", json!(gone_cart));

    CartModel::query()
        .filter(CartModel::id.eq(gone_cart.id))
        .delete()
        .await?;

    let cart = Cart::new(session.clone(), None);

    cart.merge_cart(&customer).await?;

    assert!(!session.has("cart"));

    Ok(())
}

#[laravel::test]
async fn should_keep_holding_the_merged_cart_once_the_guest_cart_it_merged_into_it_has_been_taken_away(
    app: Application,
) -> laravel::Result<()> {
    let guest_product = create_simple_product(json!({})).await?;

    let customer_product = create_simple_product(json!({})).await?;

    let session = CartSession::default();
    let cart = Cart::new(session.clone(), None);

    cart.add_product(&guest_product, json!({ "product_id": guest_product.id, "quantity": 1 }))
        .await?;

    let guest_cart_id = cart.get_cart().await?.expect("the guest cart is held").id;

    let customer = Customer::factory().create().await?;

    let customer_cart = create!(CartModel::factory() {
        customer_id: customer.id,
        is_guest: false,
        is_active: true,
    })
    .await?;

    cart.set_cart(customer_cart.clone()).await?;

    cart.add_product(
        &customer_product,
        json!({ "product_id": customer_product.id, "quantity": 1 }),
    )
    .await?;

    cart.merge_cart(&customer).await?;

    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(customer_cart.id));
    assert!(!session.has("cart"));

    app.assert_database_has("cart", json!({ "id": customer_cart.id, "is_active": true }))
        .await;

    app.assert_database_missing("cart", json!({ "id": guest_cart_id }))
        .await;

    for product_id in [guest_product.id, customer_product.id] {
        app.assert_database_has(
            "cart_items",
            json!({
                "cart_id": customer_cart.id,
                "product_id": product_id,
            }),
        )
        .await;
    }

    Ok(())
}
