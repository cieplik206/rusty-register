//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/WishlistMoveAtomicityTest.php`.

use app::models::checkout::CartItem;
use app::models::customer::Wishlist;
use laravel::event::Event;
use laravel::model::Deleted;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{float, id_at};
use crate::support::product::create_simple_product;
use crate::support::shop::{Shopper, data_get};

/// `failOnCartItemRemoval()`: removing the cart item fails, the way a database error or a
/// throwing observer would, once the wishlist row has already been written. PHP throws from a
/// `CartItem::deleting` callback; here a listener at dispatch of the item's `Deleted` event fails
/// the write inside the move's transaction.
fn fail_on_cart_item_removal() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<Deleted<CartItem>>| {
                Err::<(), _>(laravel::Error::msg("cart item refused to go"))
            });
        })
        .create()
}

// Moving A Cart Item To The Wishlist

#[laravel::test(app = fail_on_cart_item_removal)]
async fn should_leave_the_product_in_neither_place_twice_when_the_cart_item_cannot_be_removed(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    let moved = shopper.cart_facade().await?.move_to_wishlist(cart_item_id, 1).await;

    assert!(moved.is_err(), "Moving the item should fail.");

    assert_eq!(
        Wishlist::query()
            .filter(Wishlist::customer_id.eq(customer.id))
            .filter(Wishlist::product_id.eq(product.id))
            .count()
            .await?,
        0
    );
    assert_eq!(
        CartItem::query().filter(CartItem::id.eq(cart_item_id)).count().await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_add_to_the_quantity_of_a_wishlist_row_the_product_is_already_on(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );
    shopper.cart_facade().await?.move_to_wishlist(item_id, 2).await?;

    let rows = Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer.id))
        .filter(Wishlist::product_id.eq(product.id))
        .get()
        .await?;

    assert_eq!(rows.len(), 1);

    let item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );
    shopper.cart_facade().await?.move_to_wishlist(item_id, 3).await?;

    let rows = Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer.id))
        .filter(Wishlist::product_id.eq(product.id))
        .get()
        .await?;

    assert_eq!(rows.len(), 1);
    assert_eq!(
        float(&data_get(
            rows[0].additional.as_ref().unwrap_or(&serde_json::Value::Null),
            "quantity"
        )) as i64,
        5
    );
    Ok(())
}

#[laravel::test]
async fn should_write_the_wishlist_row_and_drop_the_cart_item_together(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper.cart_facade().await?.move_to_wishlist(cart_item_id, 1).await?;

    assert_eq!(
        Wishlist::query()
            .filter(Wishlist::customer_id.eq(customer.id))
            .filter(Wishlist::product_id.eq(product.id))
            .count()
            .await?,
        1
    );
    assert_eq!(
        CartItem::query().filter(CartItem::id.eq(cart_item_id)).count().await?,
        0
    );
    Ok(())
}
