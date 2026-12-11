//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/DownloadableLinkScopeTest.php`.

use app::models::checkout::CartItem;
use app::models::product::{Product, ProductDownloadableLinkTranslation};
use app::models::sales::DownloadableLinkPurchased;
use app::sales::downloadable_link_purchased::save_links;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{current_cart, downloadable_link_ids, first_order_item};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::create_downloadable_product;
use crate::support::route;
use crate::support::shop::Shopper;

/// `$product->downloadable_links()->get()->pluck('title')`, sorted.
async fn sorted_link_titles(product: &Product) -> laravel::Result<Vec<Option<String>>> {
    let mut titles = ProductDownloadableLinkTranslation::query()
        .filter(
            ProductDownloadableLinkTranslation::product_downloadable_link_id
                .is_in(downloadable_link_ids(product).await?),
        )
        .pluck(ProductDownloadableLinkTranslation::title)
        .await?;
    titles.sort();

    Ok(titles)
}

// Cart

#[laravel::test]
async fn should_keep_only_the_product_s_own_links_when_a_downloadable_product_is_added_to_the_cart(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let other_product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let own_link_ids = downloadable_link_ids(&product).await?;

    let mut links = own_link_ids.clone();
    links.extend(downloadable_link_ids(&other_product).await?);

    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({ "product_id": product.id, "quantity": 1, "links": links }),
        )
        .await
        .assert_ok();

    let cart = current_cart(&shopper).await?;
    let item = CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .filter(CartItem::parent_id.is_null())
        .order_by(CartItem::id)
        .first_or_fail()
        .await?;

    assert_eq!(item.additional.unwrap_or_default()["links"], json!(own_link_ids));
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_downloadable_product_whose_requested_links_all_belong_to_another_product(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let other_product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    shopper
        .post_json(
            route("shop.api.checkout.cart.store"),
            json!({
                "product_id": product.id,
                "quantity": 1,
                "links": downloadable_link_ids(&other_product).await?,
            }),
        )
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("product::app.checkout.cart.missing-links", &[]));

    app.assert_database_missing("cart_items", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

// Purchased Links

#[laravel::test]
async fn should_only_grant_the_links_of_an_ordered_item_s_own_product(_app: Application) -> laravel::Result<()> {
    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let other_product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let mut links = downloadable_link_ids(&product).await?;
    links.extend(downloadable_link_ids(&other_product).await?);

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(product.clone()),
            json!({ "additional": { "links": links } }),
        )],
        None,
    )
    .await?;

    let order_item = first_order_item(&order).await?;

    save_links(&order_item).await?;

    let mut granted = DownloadableLinkPurchased::query()
        .filter(DownloadableLinkPurchased::order_item_id.eq(order_item.id))
        .pluck(DownloadableLinkPurchased::name)
        .await?;
    granted.sort();

    assert_eq!(granted, sorted_link_titles(&product).await?);
    Ok(())
}
