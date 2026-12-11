//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartQuantityTest.php`.

use app::models::checkout::CartItem;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{downloadable_link_ids, float, latest_cart_item};
use crate::support::product::{create_downloadable_product, create_simple_product};
use crate::support::route;
use crate::support::shop::Shopper;

fn quantities(item: &CartItem, quantity: Value) -> Value {
    json!({ "qty": { item.id.to_string(): quantity } })
}

// Updating A Quantity

#[laravel::test]
async fn should_refuse_a_decimal_quantity_rather_than_storing_it_rounded(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let mut item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, json!(2.5)))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("qty.{}", item.id)]);

    item.refresh().await?;
    assert_eq!(item.quantity, 1);
    Ok(())
}

/// `it('should refuse a quantity that is not a number at all')`, for one row of its dataset.
async fn refuses_the_quantity(app: &Application, quantity: Value) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let mut item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, quantity))
        .await
        .assert_unprocessable();

    item.refresh().await?;
    assert_eq!(item.quantity, 1);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_quantity_that_is_not_a_number_at_all__dataset_text(app: Application) -> laravel::Result<()> {
    refuses_the_quantity(&app, json!("two")).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_quantity_that_is_not_a_number_at_all__dataset_negative(
    app: Application,
) -> laravel::Result<()> {
    refuses_the_quantity(&app, json!(-1)).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_quantity_that_is_not_a_number_at_all__dataset_empty(app: Application) -> laravel::Result<()> {
    refuses_the_quantity(&app, json!("")).await
}

#[laravel::test]
async fn should_still_take_a_whole_quantity(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let mut item = latest_cart_item().await?;

    let response = shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, json!(3)))
        .await;
    response.assert_ok();

    item.refresh().await?;
    assert_eq!(item.quantity, 3);
    assert_eq!(float(&response.json()["data"]["sub_total"]), 300.0);
    Ok(())
}

#[laravel::test]
async fn should_take_the_cart_being_updated_with_no_quantity_changed_as_the_cart_page_posts_it(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let mut item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), json!({ "qty": [] }))
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.cart.index.quantity-update", &[]));

    item.refresh().await?;
    assert_eq!(item.quantity, 1);
    Ok(())
}

#[laravel::test]
async fn should_still_remove_the_item_when_the_quantity_is_set_to_zero(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, json!(0)))
        .await;

    assert!(CartItem::query().find(item.id).await?.is_none());
    Ok(())
}

// Quantity By Product Type

#[laravel::test]
async fn should_hold_a_downloadable_product_at_one_however_many_are_added(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    shopper
        .add_product_to_cart(
            product.id,
            5,
            json!({ "links": downloadable_link_ids(&product).await? }),
        )
        .await
        .assert_ok();

    let item = latest_cart_item().await?;

    assert_eq!(item.quantity, 1);
    assert_eq!(item.base_total, item.base_price);
    Ok(())
}

#[laravel::test]
async fn should_hold_a_downloadable_product_at_one_when_it_is_added_twice(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let links = downloadable_link_ids(&product).await?;

    shopper
        .add_product_to_cart(product.id, 1, json!({ "links": links }))
        .await
        .assert_ok();
    shopper
        .add_product_to_cart(product.id, 1, json!({ "links": links }))
        .await
        .assert_ok();

    let items = CartItem::query()
        .filter(CartItem::product_id.eq(product.id))
        .get()
        .await?;

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].quantity, 1);
    assert_eq!(items[0].base_total, items[0].base_price);
    Ok(())
}

#[laravel::test]
async fn should_still_add_up_the_quantity_when_a_simple_product_is_added_twice(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();
    shopper.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();

    assert_eq!(latest_cart_item().await?.quantity, 2);
    Ok(())
}

#[laravel::test]
async fn should_hold_a_downloadable_product_at_one_when_its_quantity_is_updated(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    shopper
        .add_product_to_cart(
            product.id,
            1,
            json!({ "links": downloadable_link_ids(&product).await? }),
        )
        .await
        .assert_ok();

    let mut item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, json!(5)))
        .await
        .assert_ok();

    item.refresh().await?;
    assert_eq!(item.quantity, 1);
    assert_eq!(item.base_total, item.base_price);
    Ok(())
}

#[laravel::test]
async fn should_still_let_a_simple_product_change_quantity(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let mut item = latest_cart_item().await?;

    shopper
        .put_json(route("shop.api.checkout.cart.update"), quantities(&item, json!(4)))
        .await
        .assert_ok();

    item.refresh().await?;
    assert_eq!(item.quantity, 4);
    Ok(())
}
