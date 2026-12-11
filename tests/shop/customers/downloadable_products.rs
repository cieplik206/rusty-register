//! Port of `packages/Webkul/Shop/tests/Feature/Customers/DownloadableProductsTest.php`.

use app::models::sales::DownloadableLinkPurchased;
use app::sales::downloadable_link_purchased::save_links;
use app::support::routes::Param;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::checkout::{downloadable_link_ids, first_order_item};
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_downloadable_product;
use crate::support::shop::Shopper;
use crate::support::{json_values, merge, route, route_with};

/// `route('shop.customers.account.downloadable_products.download', ['id' => $id])`.
fn download_route(id: u32) -> String {
    route_with(
        "shop.customers.account.downloadable_products.download",
        vec![Param::Named("id".into(), id.to_string())],
    )
}

// Listing

#[laravel::test]
async fn should_return_the_downloadable_products_page(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(route("shop.customers.account.downloadable_products.index")))
        .await
        .assert_ok();
    Ok(())
}

// Downloading

#[laravel::test]
async fn should_not_find_a_purchased_link_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(download_route(999999)))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_not_find_the_purchased_link_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "additional": { "links": downloadable_link_ids(&product).await? } }),
        )],
        None,
    )
    .await?;

    save_links(&first_order_item(&order).await?).await?;

    let purchased = DownloadableLinkPurchased::query().first_or_fail().await?;

    shopper.login_as_customer(None).await?;

    shopper
        .send(shopper.get(download_route(purchased.id)))
        .await
        .assert_not_found();
    Ok(())
}

// A Failed Delivery Costs Nothing

/// `purchasedLinkOwnedByCustomer($linkOverrides)`: a purchased link of the given type, owned by the
/// customer the shopper signs in as.
async fn purchased_link_owned_by_customer(
    shopper: &Shopper,
    link_overrides: Value,
) -> laravel::Result<DownloadableLinkPurchased> {
    let customer = shopper.login_as_customer(None).await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "additional": { "links": downloadable_link_ids(&product).await? } }),
        )],
        Some(customer.clone()),
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    save_links(&first_order_item(&order).await?).await?;

    let mut purchased = DownloadableLinkPurchased::query()
        .filter(DownloadableLinkPurchased::customer_id.eq(customer.id))
        .first_or_fail()
        .await?;

    purchased
        .update_values(json_values(&merge(json!({ "status": "available" }), link_overrides)))
        .await?;

    purchased.refresh().await?;

    Ok(purchased)
}

#[laravel::test]
async fn should_not_spend_a_download_when_the_file_is_missing(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let mut purchased = purchased_link_owned_by_customer(
        &shopper,
        json!({ "type": "file", "file": "downloadable/does-not-exist.pdf" }),
    )
    .await?;

    shopper
        .send(shopper.get(download_route(purchased.id)))
        .await
        .assert_not_found();

    purchased.refresh().await?;

    assert_eq!(purchased.download_used, 0);
    Ok(())
}

#[laravel::test]
async fn should_not_spend_a_download_when_the_external_url_is_refused(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let mut purchased = purchased_link_owned_by_customer(
        &shopper,
        json!({ "type": "url", "url": "http://127.0.0.1/private-file.pdf" }),
    )
    .await?;

    shopper
        .send(shopper.get(download_route(purchased.id)))
        .await
        .assert_not_found();

    purchased.refresh().await?;

    assert_eq!(purchased.download_used, 0);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_external_url_that_is_not_http_at_all(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let mut purchased =
        purchased_link_owned_by_customer(&shopper, json!({ "type": "url", "url": "file:///etc/passwd" })).await?;

    shopper
        .send(shopper.get(download_route(purchased.id)))
        .await
        .assert_not_found();

    purchased.refresh().await?;

    assert_eq!(purchased.download_used, 0);
    Ok(())
}
