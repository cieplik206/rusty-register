//! Port of `packages/Webkul/Sales/tests/Unit/BundleOrderTest.php`.

use app::models::attribute::Attribute;
use app::models::product::{Product, ProductAttributeValue};
use app::models::sales::OrderItem;
use app::sales::order_items;
use laravel::db::{self, col};
use laravel::model::update;
use laravel::testing::prelude::*;

use crate::support::order::{OrderItemEntry, create_order, create_order_item};
use crate::support::product::{create_bundle_product, set_product_stock};

/// A bundle order item and its option items, each option item with the product it was ordered for.
struct BundleOrder {
    parent_item: OrderItem,
    bundle: Product,
    children: Vec<(OrderItem, Product)>,
}

/// `bundleOrder($parentQuantity, $childQuantities, $stock)`: a bundle order in the shape the cart
/// builds it: the parent carries the bundle and each option product is a child item carrying the
/// quantity that option contributes. PHP defaults to `2, [2, 4], 50`.
async fn bundle_order(parent_quantity: i32, child_quantities: [i32; 2], stock: i32) -> laravel::Result<BundleOrder> {
    let bundle = create_bundle_product(&[100.0, 200.0]).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(bundle.clone()),
            json!({ "qty_ordered": parent_quantity }),
        )],
        None,
    )
    .await?;

    let mut parent_item = order.items[0].clone();

    let mut children = Vec::new();

    for (index, option_product) in bundle.bundle_options[0].bundle_option_products.iter().enumerate() {
        let product = set_product_stock(&Product::find_or_fail(option_product.product_id).await?, stock).await?;

        let mut child = create_order_item(
            &order,
            OrderItemEntry::with(
                Some(product.clone()),
                json!({ "parent_id": parent_item.id, "qty_ordered": child_quantities[index] }),
            ),
        )
        .await?;
        child.refresh().await?;

        children.push((child, product));
    }

    parent_item.refresh().await?;

    Ok(BundleOrder {
        parent_item,
        bundle,
        children,
    })
}

/// `reservedForBundle($product)`: the quantity reserved against a product across every channel.
async fn reserved_for_bundle(product: &Product) -> laravel::Result<i64> {
    Ok(db::table("product_ordered_inventories")
        .filter(col("product_id").eq(product.id))
        .sum::<i64>("qty")
        .await?
        .unwrap_or(0))
}

/// `manageStockForBundleOption($product, $enabled)`: turn a product's stock management on or off,
/// as the admin's manage stock checkbox does.
async fn manage_stock_for_bundle_option(product: &Product, enabled: bool) -> laravel::Result<Product> {
    let attribute_id = Attribute::query()
        .filter(Attribute::code.eq("manage_stock"))
        .value(Attribute::id)
        .await?;

    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(attribute_id.unwrap_or_default())) {
        boolean_value: Some(enabled),
    })
    .await?;

    Product::find_or_fail(product.id).await
}

// Reserving A Bundle's Inventory

#[laravel::test]
async fn should_reserve_each_bundle_option_against_its_own_product_for_its_own_quantity(
    _app: Application,
) -> laravel::Result<()> {
    let BundleOrder {
        parent_item, children, ..
    } = bundle_order(2, [2, 4], 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_for_bundle(&children[0].1).await?, 2);
    assert_eq!(reserved_for_bundle(&children[1].1).await?, 4);
    Ok(())
}

#[laravel::test]
async fn should_reserve_nothing_against_the_bundle_itself_which_holds_no_stock_of_its_own(
    _app: Application,
) -> laravel::Result<()> {
    let BundleOrder {
        parent_item, bundle, ..
    } = bundle_order(2, [2, 4], 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_for_bundle(&bundle).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_bundle_quantity_for_an_option_carrying_none_of_its_own(
    _app: Application,
) -> laravel::Result<()> {
    let BundleOrder {
        parent_item, children, ..
    } = bundle_order(3, [0, 0], 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_for_bundle(&children[0].1).await?, 3);
    assert_eq!(reserved_for_bundle(&children[1].1).await?, 3);
    Ok(())
}

#[laravel::test]
async fn should_reserve_nothing_for_a_bundle_option_that_does_not_manage_stock(
    _app: Application,
) -> laravel::Result<()> {
    let BundleOrder {
        mut parent_item,
        children,
        ..
    } = bundle_order(2, [2, 4], 50).await?;

    manage_stock_for_bundle_option(&children[0].1, false).await?;

    parent_item.refresh().await?;
    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_for_bundle(&children[0].1).await?, 0);
    assert_eq!(reserved_for_bundle(&children[1].1).await?, 4);
    Ok(())
}

// Releasing It Again

#[laravel::test]
async fn should_release_what_a_bundle_option_reserved_once_nothing_was_shipped(
    _app: Application,
) -> laravel::Result<()> {
    let BundleOrder {
        parent_item, children, ..
    } = bundle_order(2, [2, 4], 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    for (child, _) in &children {
        order_items::update_product_ordered_inventories(child).await?;
    }

    assert_eq!(reserved_for_bundle(&children[0].1).await?, 0);
    assert_eq!(reserved_for_bundle(&children[1].1).await?, 0);
    Ok(())
}
