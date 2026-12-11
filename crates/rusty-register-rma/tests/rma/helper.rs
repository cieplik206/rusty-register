//! What the returns of an ordered item hold back: its quantity, and its refund.

use laravel::testing::prelude::*;
use rusty_register_rma::enums::DefaultRmaStatus;
use rusty_register_rma::helper::{RemainingQty, can_refund_after_rma, remaining_qty_after_rma};

use crate::support;

#[laravel::test(app = support::create)]
async fn should_hold_back_the_quantity_of_returns_neither_declined_nor_canceled(
    _app: Application,
) -> laravel::Result<()> {
    let order_id = support::order("completed").await?;
    let order_item_id = support::order_item(order_id, 5, Some(7)).await?;

    for (status, quantity) in [
        (DefaultRmaStatus::Pending, 2),
        (DefaultRmaStatus::Declined, 1),
        (DefaultRmaStatus::Canceled, 1),
    ] {
        let rma = support::rma(order_id, status).await?;
        support::rma_item(&rma, order_item_id, quantity).await?;
    }

    assert_eq!(
        remaining_qty_after_rma(order_item_id).await?,
        Some(RemainingQty {
            remaining: 3,
            in_returns: 2,
        })
    );
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_find_nothing_remaining_for_an_order_item_that_does_not_exist(_app: Application) -> laravel::Result<()> {
    let order_id = support::order("completed").await?;
    let order_item_id = support::order_item(order_id, 1, None).await?;

    assert_eq!(remaining_qty_after_rma(order_item_id + 1_000_000).await?, None);
    Ok(())
}

#[laravel::test(app = support::create)]
async fn should_allow_a_refund_only_once_every_return_of_the_item_is_settled(_app: Application) -> laravel::Result<()> {
    let order_id = support::order("completed").await?;
    let order_item_id = support::order_item(order_id, 3, Some(7)).await?;

    assert!(!can_refund_after_rma(order_item_id).await?, "an item without returns");

    let solved = support::rma(order_id, DefaultRmaStatus::Solved).await?;
    support::rma_item(&solved, order_item_id, 1).await?;
    assert!(can_refund_after_rma(order_item_id).await?, "its only return is solved");

    let pending = support::rma(order_id, DefaultRmaStatus::Pending).await?;
    support::rma_item(&pending, order_item_id, 1).await?;
    assert!(
        !can_refund_after_rma(order_item_id).await?,
        "a pending return holds the refund back"
    );
    Ok(())
}
