//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/NegativeQuantityTest.php`.

use app::checkout::cart::{Cart as CartFacade, CartSession};
use app::models::customer::{Customer, Wishlist};
use app::models::product::ProductGroupedProduct;
use app::support::core;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{cart_items, dec, id_at};
use crate::support::product::{create_grouped_product, create_simple_product};
use crate::support::shop::Shopper;
use crate::support::{assert_price, route, route_with};

// Request Validation

#[laravel::test]
async fn should_refuse_to_move_a_wishlist_item_to_the_cart_with_a_negative_quantity(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    let wishlist_item = create!(Wishlist::factory() {
        channel_id: channel_id,
        product_id: product.id,
        customer_id: customer.id,
    })
    .await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route_with(
                "shop.api.customers.account.wishlist.move_to_cart",
                vec![wishlist_item.id.into()],
            ),
            json!({ "quantity": -3 }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["quantity"]);

    app.assert_database_has("wishlist_items", json!({ "id": wishlist_item.id }))
        .await;

    app.assert_database_missing("cart_items", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_negative_quantity_for_a_grouped_or_bundle_option_when_adding_to_the_cart(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    Shopper::new(&app)
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({
                "product_id": product.id,
                "qty": { product.id.to_string(): -3 },
                "bundle_option_qty": { "1": -3 },
            }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("qty.{}", product.id)])
        .assert_invalid(&["bundle_option_qty.1"]);

    app.assert_database_missing("cart_items", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_negative_quantity_when_moving_cart_items_to_the_wishlist(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.login_as_customer(None).await?;

    let response = shopper.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();
    let cart_item_id = id_at(&response, "data.items.0.id");

    shopper
        .post_json(
            route("shop.api.checkout.cart.move_to_wishlist"),
            json!({ "ids": [cart_item_id], "qty": [-3] }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["qty.0"]);

    app.assert_database_has("cart_items", json!({ "id": cart_item_id }))
        .await;
    Ok(())
}

// Cart

#[laravel::test]
async fn should_never_add_less_than_one_unit_even_when_a_negative_quantity_reaches_the_cart(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let cart = CartFacade::new(CartSession::default(), None)
        .add_product(&product, json!({ "product_id": product.id, "quantity": -3 }))
        .await?;

    let item = cart_items(&cart)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| laravel::Error::msg("The cart has no items."))?;

    assert_eq!(item.quantity, 1);
    assert_price(100.0, dec(&item.base_total), None);
    Ok(())
}

#[laravel::test]
async fn should_only_add_the_positive_quantities_of_a_grouped_product_s_own_children_to_the_cart(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_grouped_product(&[100.0, 200.0]).await?;

    let children: Vec<u32> = ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(product.id))
        .order_by(ProductGroupedProduct::id)
        .pluck(ProductGroupedProduct::associated_product_id)
        .await?;

    let unrelated = create_simple_product(json!({})).await?;

    let cart = CartFacade::new(CartSession::default(), None)
        .add_product(
            &product,
            json!({
                "product_id": product.id,
                "qty": {
                    children[0].to_string(): -3,
                    children[1].to_string(): 1,
                    unrelated.id.to_string(): 2,
                },
            }),
        )
        .await?;

    let items = cart_items(&cart).await?;

    assert_eq!(
        items.iter().map(|item| item.product_id).collect::<Vec<_>>(),
        vec![children[1]]
    );
    assert_eq!(items[0].quantity, 1);
    Ok(())
}
