//! Port of `packages/Webkul/Sales/tests/Unit/DownloadableLinkPurchasedTest.php`.

use app::models::sales::{DownloadableLinkPurchased, Order, OrderItem};
use app::sales::downloadable_link_purchased;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::{is_empty, json_values};

/// `purchasedLinkFor($orderItem, $downloadsBought, $attributes)`: a purchased downloadable link
/// bought with the given ordered item.
async fn purchased_link_for(
    order_item: &OrderItem,
    downloads_bought: i32,
    attributes: Value,
) -> laravel::Result<DownloadableLinkPurchased> {
    let order = Order::find_or_fail(order_item.order_id.unwrap_or_default()).await?;

    let mut link = create!(DownloadableLinkPurchased {
        name: "Manual",
        product_name: order_item.name.clone(),
        r#type: "file",
        file: "downloadable/manual.pdf",
        file_name: "manual.pdf",
        download_bought: downloads_bought,
        download_used: 0,
        download_canceled: 0,
        status: "available",
        customer_id: order.customer_id.unwrap_or_default(),
        order_id: order.id,
        order_item_id: order_item.id,
    })
    .await?;

    if !is_empty(&attributes) {
        link.update_values(json_values(&attributes)).await?;
        link.refresh().await?;
    }

    Ok(link)
}

/// `purchasedLink($downloadsBought, $attributes)`: an invoiced order carrying one purchased
/// downloadable link entitled to the given downloads.
async fn purchased_link(downloads_bought: i32, attributes: Value) -> laravel::Result<DownloadableLinkPurchased> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    invoice_order(&order, vec![], None, None).await?;

    purchased_link_for(&order.items[0], downloads_bought, attributes).await
}

/// `consume($link)`: spend one download through the repository.
async fn consume(link: &DownloadableLinkPurchased) -> laravel::Result<bool> {
    downloadable_link_purchased::consume_download(link.id).await
}

/// `$link->order_item`.
async fn order_item_of(link: &DownloadableLinkPurchased) -> laravel::Result<OrderItem> {
    OrderItem::find_or_fail(link.order_item_id).await
}

// Spending A Download

#[laravel::test]
async fn should_spend_one_download_per_request_until_the_entitlement_is_gone(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(3, json!({})).await?;

    assert!(consume(&link).await?);
    assert!(consume(&link).await?);
    assert!(consume(&link).await?);
    assert!(!consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 3);
    Ok(())
}

#[laravel::test]
async fn should_expire_the_purchased_link_once_its_last_download_is_spent(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(1, json!({})).await?;

    assert!(consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.status.as_deref(), Some("expired"));
    assert_eq!(link.download_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_leave_the_link_available_while_downloads_remain(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(2, json!({})).await?;

    assert!(consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.status.as_deref(), Some("available"));
    assert_eq!(link.download_used, 1);
    Ok(())
}

// Refusing One

#[laravel::test]
async fn should_refuse_a_download_when_the_entitlement_is_already_spent(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(1, json!({ "download_used": 1 })).await?;

    assert!(!consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_download_when_every_remaining_one_has_been_canceled(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(2, json!({ "download_canceled": 2 })).await?;

    assert!(!consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_download_for_a_purchased_link_that_does_not_exist(_app: Application) -> laravel::Result<()> {
    assert!(!downloadable_link_purchased::consume_download(999999).await?);
    Ok(())
}

// Counting From The Stored Value

#[laravel::test]
async fn should_count_the_download_against_the_stored_value_not_one_read_earlier(
    _app: Application,
) -> laravel::Result<()> {
    let mut link = purchased_link(5, json!({})).await?;

    update!(DownloadableLinkPurchased::query().filter(DownloadableLinkPurchased::id.eq(link.id)) {
        download_used: 2,
    })
    .await?;

    assert!(consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 3);
    Ok(())
}

// Unlimited Downloads

#[laravel::test]
async fn should_keep_serving_a_link_bought_with_no_download_limit(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(0, json!({})).await?;

    assert!(consume(&link).await?);
    assert!(consume(&link).await?);
    assert!(consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 3);
    assert_eq!(link.status.as_deref(), Some("available"));
    Ok(())
}

// Revoking On Refund Or Cancellation

#[laravel::test]
async fn should_expire_the_link_and_give_up_its_unspent_downloads_when_revoked(
    _app: Application,
) -> laravel::Result<()> {
    let mut link = purchased_link(3, json!({})).await?;

    consume(&link).await?;

    downloadable_link_purchased::update_status(&order_item_of(&link).await?, "expired").await?;

    link.refresh().await?;
    assert_eq!(link.status.as_deref(), Some("expired"));
    assert_eq!(link.download_canceled, 2);
    assert!(!consume(&link).await?);
    Ok(())
}

#[laravel::test]
async fn should_expire_an_unlimited_link_when_revoked_without_cancelling_a_negative_amount(
    _app: Application,
) -> laravel::Result<()> {
    let mut link = purchased_link(0, json!({})).await?;

    consume(&link).await?;

    downloadable_link_purchased::update_status(&order_item_of(&link).await?, "expired").await?;

    link.refresh().await?;
    assert_eq!(link.status.as_deref(), Some("expired"));
    assert_eq!(link.download_canceled, 0);
    Ok(())
}

// Invoicing

#[laravel::test]
async fn should_make_the_link_available_again_when_it_is_invoiced(_app: Application) -> laravel::Result<()> {
    let mut link = purchased_link(2, json!({ "status": "pending" })).await?;

    downloadable_link_purchased::update_status(&order_item_of(&link).await?, "available").await?;

    link.refresh().await?;
    assert_eq!(link.status.as_deref(), Some("available"));
    Ok(())
}

#[laravel::test]
async fn should_not_spend_more_downloads_than_the_invoiced_quantity_entitles(_app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(None, json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;

    invoice_order(&order, vec![(order.items[0].id, 1)], None, None).await?;

    let mut link = purchased_link_for(&order.items[0], 2, json!({})).await?;

    assert!(consume(&link).await?);
    assert!(!consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 1);
    Ok(())
}

#[laravel::test]
async fn should_scale_the_entitlement_to_its_own_item_not_the_whole_order(_app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![
            OrderItemEntry::with(None, json!({ "qty_ordered": 3 })),
            OrderItemEntry::with(None, json!({ "qty_ordered": 7 })),
        ],
        None,
    )
    .await?;

    let downloadable_item = order.items.iter().find(|item| item.qty_ordered == Some(3)).unwrap();
    let other_item = order.items.iter().find(|item| item.qty_ordered == Some(7)).unwrap();

    invoice_order(&order, vec![(downloadable_item.id, 1), (other_item.id, 7)], None, None).await?;

    let mut link = purchased_link_for(downloadable_item, 6, json!({})).await?;

    assert!(consume(&link).await?);
    assert!(consume(&link).await?);
    assert!(!consume(&link).await?);
    link.refresh().await?;
    assert_eq!(link.download_used, 2);
    Ok(())
}
