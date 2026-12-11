//! Port of `packages/Webkul/Sales/tests/Unit/OrderedInventoryTest.php`.

use app::models::attribute::Attribute;
use app::models::product::{Product, ProductAttributeValue, ProductOrderedInventory};
use app::models::sales::{Order, OrderItem};
use app::sales::exceptions::InsufficientInventory;
use app::sales::{order_items, orders};
use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use crate::support::order::{OrderItemEntry, create_order, create_order_item};
use crate::support::product::{create_configurable_product, create_simple_product, default_channel, set_product_stock};

/// A configurable order item, the configurable it was ordered for, and its variant child with the
/// variant.
struct ConfigurableOrderItem {
    parent_item: OrderItem,
    product: Product,
    child: OrderItem,
    variant: Product,
}

/// `configurableOrderItem($orderedQuantity, $variantStock)`: a configurable order item whose
/// variant child carries no quantity of its own, which is the shape the cart builds: the parent
/// holds the quantity and the child holds the stock. PHP defaults the stock to `50`.
async fn configurable_order_item(ordered_quantity: i32, variant_stock: i32) -> laravel::Result<ConfigurableOrderItem> {
    let product = create_configurable_product(&[100.0, 200.0]).await?;

    let variant = set_product_stock(&product.variants[0], variant_stock).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "qty_ordered": ordered_quantity }),
        )],
        None,
    )
    .await?;

    let mut parent_item = order.items[0].clone();

    let child = create_order_item(
        &order,
        OrderItemEntry::with(
            Some(variant.clone()),
            json!({ "parent_id": parent_item.id, "qty_ordered": 0 }),
        ),
    )
    .await?;

    parent_item.refresh().await?;

    Ok(ConfigurableOrderItem {
        parent_item,
        product,
        child,
        variant,
    })
}

/// `reservedQuantity($product)`: the quantity reserved against a product across the channels it is
/// carried by.
async fn reserved_quantity(product: &Product) -> laravel::Result<i64> {
    Ok(db::table("product_ordered_inventories")
        .filter(col("product_id").eq(product.id))
        .sum::<i64>("qty")
        .await?
        .unwrap_or(0))
}

/// `setManageStock($product, $enabled)`: switch a product's inventory management on or off, as the
/// admin's manage stock checkbox does.
async fn set_manage_stock(product: &Product, enabled: bool) -> laravel::Result<Product> {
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

/// `$parentItem->order`.
async fn order_of(item: &OrderItem) -> laravel::Result<Order> {
    let mut order = Order::find_or_fail(item.order_id.unwrap_or_default()).await?;
    order.load(Order::items).await?;
    Ok(order)
}

/// `$order->refresh()`, the loaded items included.
async fn refresh(order: &mut Order) -> laravel::Result<()> {
    order.refresh().await?;
    order.load(Order::items).await?;
    Ok(())
}

// Reserving Against A Composite Item's Child

#[laravel::test]
async fn should_reserve_the_ordered_quantity_against_a_configurable_variant(_app: Application) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item, variant, ..
    } = configurable_order_item(3, 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_quantity(&variant).await?, 3);
    Ok(())
}

#[laravel::test]
async fn should_reserve_a_composite_child_own_quantity_when_it_carries_one_as_a_bundle_child_does(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        mut parent_item,
        mut child,
        variant,
        ..
    } = configurable_order_item(3, 50).await?;

    update!(child { qty_ordered: Some(5) }).await?;

    parent_item.refresh().await?;
    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_quantity(&variant).await?, 5);
    Ok(())
}

#[laravel::test]
async fn should_reserve_nothing_against_the_configurable_parent_which_holds_no_stock(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item, product, ..
    } = configurable_order_item(3, 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_quantity(&product).await?, 0);
    Ok(())
}

// Adding To An Existing Reservation

#[laravel::test]
async fn should_add_to_a_reservation_the_product_already_holds(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 50).await?;

    create!(ProductOrderedInventory {
        qty: 2,
        product_id: product.id,
        channel_id: default_channel().await?.id,
    })
    .await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 3 }))],
        None,
    )
    .await?;

    order_items::manage_inventory(&order.items[0]).await?;

    assert_eq!(reserved_quantity(&product).await?, 5);
    Ok(())
}

// Refusing An Order The Stock Cannot Cover

#[laravel::test]
async fn should_refuse_a_configurable_order_for_more_units_than_the_variant_has_in_stock(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item, variant, ..
    } = configurable_order_item(3, 2).await?;

    match order_items::manage_inventory(&parent_item).await {
        Err(error) => assert!(
            error.is::<InsufficientInventory>(),
            "expected InsufficientInventory, got: {error}"
        ),
        Ok(()) => panic!("expected InsufficientInventory, but the inventory was reserved"),
    }

    assert_eq!(reserved_quantity(&variant).await?, 0);
    Ok(())
}

// Reserving Against A Simple Item

#[laravel::test]
async fn should_reserve_the_ordered_quantity_against_a_simple_product(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 50).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    order_items::manage_inventory(&order.items[0]).await?;

    assert_eq!(reserved_quantity(&product).await?, 2);
    Ok(())
}

// Releasing The Reservation On Cancellation

#[laravel::test]
async fn should_release_a_configurable_variant_reservation_when_the_order_is_canceled(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item, variant, ..
    } = configurable_order_item(3, 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    assert_eq!(reserved_quantity(&variant).await?, 3);

    orders::cancel(&order_of(&parent_item).await?).await?;

    assert_eq!(reserved_quantity(&variant).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_release_a_simple_product_reservation_when_the_order_is_canceled(
    _app: Application,
) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 50).await?;

    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    order_items::manage_inventory(&order.items[0]).await?;

    refresh(&mut order).await?;
    orders::cancel(&order).await?;

    assert_eq!(reserved_quantity(&product).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_leave_nothing_reserved_when_a_partly_shipped_configurable_order_is_canceled(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item,
        mut child,
        variant,
        ..
    } = configurable_order_item(3, 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    update!(ProductOrderedInventory::query().filter(ProductOrderedInventory::product_id.eq(variant.id)) { qty: 2 })
        .await?;

    update!(child { qty_shipped: Some(1) }).await?;

    child.refresh().await?;
    order_items::update_product_ordered_inventories(&child).await?;

    assert_eq!(reserved_quantity(&variant).await?, 0);
    Ok(())
}

// Releasing When Inventory Management Is Switched Off

#[laravel::test]
async fn should_release_the_reservation_of_a_canceled_order_whose_product_no_longer_manages_stock(
    _app: Application,
) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 50).await?;

    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 3 }))],
        None,
    )
    .await?;

    order_items::manage_inventory(&order.items[0]).await?;

    assert_eq!(reserved_quantity(&product).await?, 3);

    set_manage_stock(&product, false).await?;

    refresh(&mut order).await?;
    orders::cancel(&order).await?;

    assert_eq!(reserved_quantity(&product).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_release_a_canceled_configurable_order_whose_variant_no_longer_manages_stock(
    _app: Application,
) -> laravel::Result<()> {
    let ConfigurableOrderItem {
        parent_item, variant, ..
    } = configurable_order_item(3, 50).await?;

    order_items::manage_inventory(&parent_item).await?;

    set_manage_stock(&variant, false).await?;

    orders::cancel(&order_of(&parent_item).await?).await?;

    assert_eq!(reserved_quantity(&variant).await?, 0);
    Ok(())
}

#[laravel::test]
async fn should_reserve_and_release_nothing_for_a_product_that_never_managed_stock(
    _app: Application,
) -> laravel::Result<()> {
    let product = set_manage_stock(
        &set_product_stock(&create_simple_product(json!({})).await?, 50).await?,
        false,
    )
    .await?;

    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({ "qty_ordered": 3 }))],
        None,
    )
    .await?;

    order_items::manage_inventory(&order.items[0]).await?;

    refresh(&mut order).await?;
    orders::cancel(&order).await?;

    assert!(
        !ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(product.id))
            .exists()
            .await?
    );
    Ok(())
}
