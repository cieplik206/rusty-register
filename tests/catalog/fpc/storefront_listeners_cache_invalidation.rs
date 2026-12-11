//! Port of `packages/Webkul/FPC/tests/Feature/StorefrontListenersCacheInvalidationTest.php`.
//!
//! The PHP order and refund are unsaved models with their item relations set in memory; here they
//! are saved, an order with one item of the product and a refund with one refunded item of it.

use app::fpc::PageRequest;
use app::fpc::listeners::{order, refund, review, url_rewrite};
use app::models::marketing::URLRewrite;
use app::models::product::{Product, ProductReview};
use app::models::sales::{Refund, RefundItem};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::{host_of, path_of, url_key};
use crate::support::fpc::FpcBench;
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::create_simple_product;

struct SetUp {
    bench: FpcBench,
    other_host_scope: String,
    second_scope: String,
    product: Product,
    product_path: String,
}

/// `beforeEach`: a channel on its own host, a second locale and currency, and a product.
async fn set_up() -> laravel::Result<SetUp> {
    let mut bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let other_host_scope = bench.add_channel_on_host("shop-two.test").await?;

    let second_scope = bench.add_second_scope().await?;

    let product = create_simple_product(json!({})).await?;

    let product_path = format!("/{}", url_key(&product).await?);

    Ok(SetUp {
        bench,
        other_host_scope,
        second_scope,
        product,
        product_path,
    })
}

/// `cachedEverywhere($path)`: the path cached for a guest in the current scope, a second locale
/// and currency, and a channel on its own host.
async fn cached_everywhere(set_up: &SetUp, path: &str) -> laravel::Result<Vec<PageRequest>> {
    Ok(vec![
        set_up.bench.cache_page(path, None, None).await?,
        set_up.bench.cache_page(path, Some(&set_up.second_scope), None).await?,
        set_up
            .bench
            .cache_page(path, Some(&set_up.other_host_scope), Some("shop-two.test"))
            .await?,
    ])
}

/// `assertNoneCached($requests)`: none of the cached copies survived.
async fn assert_none_cached(bench: &FpcBench, requests: &[PageRequest]) -> laravel::Result<()> {
    for request in requests {
        let message = format!(
            "A copy of {} on {} survived.",
            path_of(&request.url),
            host_of(&request.url)
        );
        bench.assert_page_not_cached(request, &message).await?;
    }

    Ok(())
}

// Reviews And Url Rewrites

#[laravel::test]
async fn should_drop_a_product_page_everywhere_when_a_review_of_it_is_updated_or_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let review = create!(ProductReview::factory() { product_id: set_up.product.id }).await?;

    let copies = cached_everywhere(&set_up, &set_up.product_path).await?;

    review::after_update(&review).await?;

    assert_none_cached(&set_up.bench, &copies).await?;

    let copies = cached_everywhere(&set_up, &set_up.product_path).await?;

    review::before_delete(review.id).await?;

    assert_none_cached(&set_up.bench, &copies).await
}

#[laravel::test]
async fn should_drop_a_rewritten_path_everywhere_when_its_url_rewrite_is_updated_or_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let rewrite = create!(URLRewrite::factory() { request_path: "old-summer-sale" }).await?;

    let copies = cached_everywhere(&set_up, "/old-summer-sale").await?;

    url_rewrite::after_update(&rewrite).await?;

    assert_none_cached(&set_up.bench, &copies).await?;

    let copies = cached_everywhere(&set_up, "/old-summer-sale").await?;

    url_rewrite::before_delete(rewrite.id).await?;

    assert_none_cached(&set_up.bench, &copies).await
}

// Orders And Refunds

#[laravel::test]
async fn should_drop_the_pages_of_the_ordered_products_everywhere_when_an_order_is_placed_or_canceled(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::of(set_up.product.clone())], None).await?;

    let mut copies = cached_everywhere(&set_up, &set_up.product_path).await?;
    copies.extend(cached_everywhere(&set_up, "/").await?);

    order::after_cancel_or_create(&order).await?;

    assert_none_cached(&set_up.bench, &copies).await
}

#[laravel::test]
async fn should_drop_the_pages_of_the_refunded_products_everywhere_when_a_refund_is_created(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let refund = Refund::factory().create().await?;
    create!(RefundItem {
        refund_id: refund.id,
        product_id: set_up.product.id,
    })
    .await?;

    let mut copies = cached_everywhere(&set_up, &set_up.product_path).await?;
    copies.extend(cached_everywhere(&set_up, "/").await?);

    refund::after_create(&refund).await?;

    assert_none_cached(&set_up.bench, &copies).await
}
