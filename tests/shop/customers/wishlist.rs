//! Port of `packages/Webkul/Shop/tests/Feature/Customers/WishlistTest.php`.

use app::models::customer::{Customer, Wishlist};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::current_channel;
use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{assert_see_text, route, route_with};

/// `wishlistItemFor($customer, $productId)`: put a product on the wishlist of the given customer on
/// the current channel.
async fn wishlist_item_for(customer: &Customer, product_id: u32) -> laravel::Result<Wishlist> {
    create!(Wishlist::factory() {
        channel_id: current_channel().await?.id,
        product_id: product_id,
        customer_id: customer.id,
    })
    .await
}

// Index

#[laravel::test]
async fn should_return_the_wishlist_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    wishlist_item_for(&customer, product.id).await?;

    shopper.login_as_customer(Some(customer)).await?;

    let response = shopper
        .send(shopper.get(route("shop.customers.account.wishlist.index")))
        .await;
    response.assert_ok();

    assert_see_text(
        &response,
        &trans("shop::app.customers.account.wishlist.page-title", &[]),
    );
    Ok(())
}

#[laravel::test]
async fn should_list_the_wishlisted_items_of_the_customer_via_the_api(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    wishlist_item_for(&customer, product.id).await?;

    wishlist_item_for(&Customer::factory().create().await?, product.id).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .get_json(route("shop.api.customers.account.wishlist.index"))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.product.id", product.id);
    Ok(())
}

// Store

#[laravel::test]
async fn should_fail_validation_when_product_id_is_missing_on_wishlist_store(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(route("shop.api.customers.account.wishlist.store"), json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["product_id"]);
    Ok(())
}

#[laravel::test]
async fn should_add_a_product_to_the_wishlist(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.api.customers.account.wishlist.store"),
            json!({ "product_id": product.id }),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "data.message",
            trans("shop::app.customers.account.wishlist.success", &[]),
        );

    app.assert_database_has(
        "wishlist_items",
        json!({
            "customer_id": customer.id,
            "product_id": product.id,
            "channel_id": current_channel().await?.id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_take_a_product_off_the_wishlist_when_it_is_added_a_second_time(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route("shop.api.customers.account.wishlist.store"),
            json!({ "product_id": product.id }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.api.customers.account.wishlist.store"),
            json!({ "product_id": product.id }),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "data.message",
            trans("shop::app.customers.account.wishlist.removed", &[]),
        );

    app.assert_database_missing(
        "wishlist_items",
        json!({ "customer_id": customer.id, "product_id": product.id }),
    )
    .await;
    Ok(())
}

// Remove

#[laravel::test]
async fn should_remove_a_product_from_the_wishlist(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let wishlist_item = wishlist_item_for(&customer, product.id).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .delete_json(
            route_with(
                "shop.api.customers.account.wishlist.destroy",
                vec![wishlist_item.id.into()],
            ),
            json!({}),
        )
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.customers.account.wishlist.removed", &[]));

    app.assert_database_missing("wishlist_items", json!({ "id": wishlist_item.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_not_remove_the_wishlist_item_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let wishlist_item = wishlist_item_for(
        &Customer::factory().create().await?,
        create_simple_product(json!({})).await?.id,
    )
    .await?;

    shopper.login_as_customer(None).await?;

    shopper
        .delete_json(
            route_with(
                "shop.api.customers.account.wishlist.destroy",
                vec![wishlist_item.id.into()],
            ),
            json!({}),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "data.message",
            trans("shop::app.customers.account.wishlist.remove-fail", &[]),
        );

    app.assert_database_has("wishlist_items", json!({ "id": wishlist_item.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_remove_all_products_from_the_wishlist(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    for _index in 1..=2 {
        wishlist_item_for(&customer, create_simple_product(json!({})).await?.id).await?;
    }

    let customer_id = customer.id;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .delete_json(route("shop.api.customers.account.wishlist.destroy_all"), json!({}))
        .await
        .assert_ok()
        .assert_json_path(
            "data.message",
            trans("shop::app.customers.account.wishlist.removed", &[]),
        );

    app.assert_database_missing("wishlist_items", json!({ "customer_id": customer_id }))
        .await;
    Ok(())
}

// Move To Cart

#[laravel::test]
async fn should_move_a_wishlist_item_to_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let wishlist_item = wishlist_item_for(&customer, product.id).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .post_json(
            route_with(
                "shop.api.customers.account.wishlist.move_to_cart",
                vec![wishlist_item.id.into()],
            ),
            json!({ "quantity": 2 }),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("shop::app.customers.account.wishlist.moved-success", &[]),
        );

    app.assert_database_missing("wishlist_items", json!({ "id": wishlist_item.id }))
        .await;

    shopper.assert_cart_has_product(product.id, 2).await;
    Ok(())
}

#[laravel::test]
async fn should_not_move_the_wishlist_item_of_another_customer_to_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let wishlist_item = wishlist_item_for(&Customer::factory().create().await?, product.id).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .post_json(
            route_with(
                "shop.api.customers.account.wishlist.move_to_cart",
                vec![wishlist_item.id.into()],
            ),
            json!({ "quantity": 1 }),
        )
        .await
        .assert_not_found();

    app.assert_database_has("wishlist_items", json!({ "id": wishlist_item.id }))
        .await;

    shopper.assert_cart_is_empty().await;
    Ok(())
}
