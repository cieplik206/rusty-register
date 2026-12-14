//! Port of `packages/Webkul/Admin/tests/Feature/Sales/RMA`.

mod custom_field;
mod mass_delete;
mod reason;
mod return_period;
mod rules;
mod status;

use app::models::rma::{RMA, RMAItem};
use app::models::sales::OrderItem;
use app::rma::enums::DefaultRmaStatus;
use app::sales::order_items;
use laravel::{mail, model::create, testing::prelude::*};

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::create_simple_product;
use crate::support::{admin_session, login_as_admin, route_with};

#[laravel::test]
async fn retrying_a_partial_cancellation_releases_only_the_requested_units(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let admin = login_as_admin().await?;
    let product = create_simple_product(json!({})).await?;
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(Some(product.clone()), json!({"qty_ordered": 3}))],
        None,
    )
    .await?;
    let item = &order.items[0];
    order_items::manage_inventory(item).await?;
    let rma = create!(RMA {
        order_id: order.id,
        rma_status_id: DefaultRmaStatus::Pending.value()
    })
    .await?;
    create!(RMAItem {
        rma_id: rma.id,
        order_item_id: item.id,
        quantity: 1u32
    })
    .await?;

    for _ in 0..2 {
        app.post(route_with(
            "admin.sales.rma.requests.update_status",
            vec![rma.id.into()],
        ))
        .with_session(admin_session(&admin))
        .json(json!({"rma_status_id": DefaultRmaStatus::ItemCanceled.value()}))
        .await
        .assert_ok()
        .assert_json_path(
            "messages",
            app::support::translator::trans("admin::app.sales.rma.all-rma.view.update-success", &[]),
        );
    }
    let item = OrderItem::find_or_fail(item.id).await?;
    assert_eq!((item.qty_canceled, item.qty_reserved), (Some(1), Some(2)));
    app.assert_database_has(
        "product_ordered_inventories",
        json!({"product_id": product.id, "qty": 2}),
    )
    .await;
    Ok(())
}
