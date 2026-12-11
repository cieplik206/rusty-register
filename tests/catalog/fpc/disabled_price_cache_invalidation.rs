//! Port of `packages/Webkul/FPC/tests/Feature/DisabledPriceCacheInvalidationTest.php`.

use std::sync::{Arc, Mutex};

use app::catalog_rule::events::CatalogRulePricesReindexed;
use app::fpc::{PageRequest, response_cache};
use app::product::events::ProductPricesReindexed;
use laravel::db::{self, QueryInfo};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{path_of, url_key};
use crate::support::fpc::FpcBench;
use crate::support::product::create_simple_product;

/// `assertPagesSurvived($requests)`: the cached pages are still there, read with the page cache
/// switched back on.
async fn assert_pages_survived(bench: &FpcBench, requests: &[&PageRequest]) -> laravel::Result<()> {
    response_cache::set_enabled(true);

    for request in requests {
        let message = format!(
            "The page {} was dropped while the page cache was disabled.",
            path_of(&request.url)
        );
        bench.assert_page_cached(request, &message).await?;
    }

    Ok(())
}

struct SetUp {
    bench: FpcBench,
    product_id: u32,
    product_page: PageRequest,
    home_page: PageRequest,
}

/// `beforeEach`: a product page and the home page cached, then the page cache disabled.
async fn set_up() -> laravel::Result<SetUp> {
    let bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let product = create_simple_product(json!({})).await?;

    let product_page = bench
        .cache_page(&format!("/{}", url_key(&product).await?), None, None)
        .await?;

    let home_page = bench.cache_page("/", None, None).await?;

    response_cache::set_enabled(false);

    Ok(SetUp {
        bench,
        product_id: product.id,
        product_page,
        home_page,
    })
}

/// The statements run while `run` runs, the `$products` spy of the PHP test: a product lookup
/// shows as a query of the `products` table.
async fn statements_while<F: Future<Output = laravel::Result<()>>>(run: F) -> laravel::Result<Vec<String>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let recording = Arc::new(Mutex::new(true));

    {
        let statements = Arc::clone(&statements);
        let recording = Arc::clone(&recording);
        db::listen(move |query: &QueryInfo| {
            if *recording.lock().unwrap_or_else(|error| error.into_inner()) {
                statements
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .push(query.sql.to_lowercase());
            }
        });
    }

    run.await?;

    *recording.lock().unwrap_or_else(|error| error.into_inner()) = false;
    let statements = statements.lock().unwrap_or_else(|error| error.into_inner()).clone();

    Ok(statements)
}

/// `$products->shouldNotHaveReceived('with')` and `shouldNotHaveReceived('findWhereIn')`.
fn assert_no_product_lookup(statements: &[String]) {
    let lookups: Vec<&String> = statements
        .iter()
        .filter(|sql| {
            sql.starts_with("select") && (sql.contains("from `products`") || sql.contains("from \"products\""))
        })
        .collect();

    assert!(lookups.is_empty(), "The reindexed products were looked up: {lookups:?}");
}

// Price Reindex With The Page Cache Disabled

#[laravel::test]
async fn should_keep_every_cached_page_when_a_full_price_reindex_is_announced_while_the_page_cache_is_disabled(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    ProductPricesReindexed { product_ids: None }.dispatch().await?;

    assert_pages_survived(&set_up.bench, &[&set_up.product_page, &set_up.home_page]).await
}

#[laravel::test]
async fn should_keep_the_pages_of_reindexed_products_without_looking_them_up_when_a_price_reindex_is_announced_while_th_7c832490(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let statements = statements_while(async {
        CatalogRulePricesReindexed {
            product_ids: Some(vec![set_up.product_id]),
        }
        .dispatch()
        .await
    })
    .await?;

    assert_pages_survived(&set_up.bench, &[&set_up.product_page, &set_up.home_page]).await?;

    assert_no_product_lookup(&statements);

    Ok(())
}

#[laravel::test]
async fn should_keep_the_pages_of_reindexed_products_without_looking_them_up_when_a_price_reindex_is_announced_while_th_368bc6e4(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let statements = statements_while(async {
        ProductPricesReindexed {
            product_ids: Some(vec![set_up.product_id]),
        }
        .dispatch()
        .await
    })
    .await?;

    assert_pages_survived(&set_up.bench, &[&set_up.product_page, &set_up.home_page]).await?;

    assert_no_product_lookup(&statements);

    Ok(())
}
