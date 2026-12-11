//! Port of `packages/Webkul/FPC/tests/Feature/PriceCacheInvalidationTest.php`.
//!
//! The PHP announcement tests replace the price indexer's `reindexProducts` / `reindexBatch` with
//! Mockery doubles that only record the call; here the real indexer runs and its step shows in
//! the sequence as `["reindex"]` when it runs statements on `product_price_indices`.

use app::catalog_rule::events::{CatalogRulePricesReindexed, CatalogRulePricesReindexing};
use app::catalog_rule::jobs::{DeleteCatalogRuleIndex, UpdateCreateCatalogRuleIndex};
use app::fpc::PageRequest;
use app::fpc::listeners::price::PER_PRODUCT_FORGET_LIMIT;
use app::models::catalog_rule::{CatalogRule, CatalogRuleProduct};
use app::models::customer::CustomerGroup;
use app::product::events::{ProductPricesReindexed, ProductPricesReindexing};
use app::product::indexers::PriceIndexer;
use laravel::container::Inject;
use laravel::db::{self, QueryInfo};
use laravel::event::Event;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{Sequence, host_of, path_of, url_key};
use crate::support::fpc::FpcBench;
use crate::support::product::{create_simple_product, default_channel};

struct SetUp {
    bench: FpcBench,
    other_host_scope: String,
    second_scope: String,
    product: app::models::product::Product,
    other_product: app::models::product::Product,
}

/// `beforeEach`: a channel on its own host, a second locale and currency, and two products.
async fn set_up() -> laravel::Result<SetUp> {
    let mut bench = FpcBench::new();
    bench.use_isolated_page_cache();

    let other_host_scope = bench.add_channel_on_host("shop-two.test").await?;

    let second_scope = bench.add_second_scope().await?;

    let product = create_simple_product(json!({})).await?;

    let other_product = create_simple_product(json!({})).await?;

    Ok(SetUp {
        bench,
        other_host_scope,
        second_scope,
        product,
        other_product,
    })
}

/// `cachePriceBearingPage($path)`: the path cached for a guest in the current scope, a second
/// locale and currency, and a channel on its own host.
async fn cache_price_bearing_page(set_up: &SetUp, path: &str) -> laravel::Result<Vec<PageRequest>> {
    Ok(vec![
        set_up.bench.cache_page(path, None, None).await?,
        set_up.bench.cache_page(path, Some(&set_up.second_scope), None).await?,
        set_up
            .bench
            .cache_page(path, Some(&set_up.other_host_scope), Some("shop-two.test"))
            .await?,
    ])
}

/// An application recording each announcement of a catalog rule reindex, with what it carried:
/// `recordReindexAnnouncements('promotions.catalog_rule.reindex', $sequence)`.
fn app_recording_catalog_rule_reindex_announcements() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(Sequence::default());
        })
        .with_events(|events, _| {
            events
                .listen_at_dispatch(
                    async |event: Event<CatalogRulePricesReindexing>, sequence: Inject<Sequence>| {
                        sequence.push(json!(["before", payload(&event.product_ids)]));
                    },
                )
                .listen_at_dispatch(
                    async |event: Event<CatalogRulePricesReindexed>, sequence: Inject<Sequence>| {
                        sequence.push(json!(["after", payload(&event.product_ids)]));
                    },
                );
        })
        .create()
}

/// An application recording each announcement of a product price reindex, with what it carried:
/// `recordReindexAnnouncements('catalog.product.price.reindex', $sequence)`. A full or selective
/// reindex announced without ids carries nothing.
fn app_recording_product_price_reindex_announcements() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(Sequence::default());
        })
        .with_events(|events, _| {
            events
                .listen_at_dispatch(
                    async |event: Event<ProductPricesReindexing>, sequence: Inject<Sequence>| {
                        sequence.push(json!(["before", payload(&event.product_ids)]));
                    },
                )
                .listen_at_dispatch(
                    async |event: Event<ProductPricesReindexed>, sequence: Inject<Sequence>| {
                        sequence.push(json!(["after", payload(&event.product_ids)]));
                    },
                );
        })
        .create()
}

/// The listener's `...$payload`: `[]` for an announcement without ids, else `[$productIds]`.
fn payload(product_ids: &Option<Vec<u32>>) -> Value {
    match product_ids {
        Some(product_ids) => json!([product_ids]),
        None => json!([]),
    }
}

/// The recorded `reindex` step: each run of statements on the price index appends `["reindex"]`.
/// The indexer reads the stored indices of every product it reindexes, so its run shows even when
/// no price changed, as the PHP double records the call whatever it would have written.
async fn record_reindex_steps(app: &Application) -> Sequence {
    let sequence = (*app.resolve::<Sequence>().await).clone();
    let recorder = sequence.clone();

    db::listen(move |query: &QueryInfo| {
        let runs_on_price_index = query.sql.to_lowercase().contains("product_price_indices");

        if runs_on_price_index && recorder.entries().last() != Some(&json!(["reindex"])) {
            recorder.push(json!(["reindex"]));
        }
    });

    sequence
}

// Page Invalidation

/// `it('should drop the pages of the products whose prices were reindexed everywhere, and leave
/// other products alone')`.
async fn assert_reindexed_product_pages_dropped(
    set_up: SetUp,
    announce: impl AsyncFnOnce(Vec<u32>) -> laravel::Result<()>,
) -> laravel::Result<()> {
    let mut copies = cache_price_bearing_page(&set_up, &format!("/{}", url_key(&set_up.product).await?)).await?;
    copies.extend(cache_price_bearing_page(&set_up, "/").await?);

    let other_product_page = set_up
        .bench
        .cache_page(&format!("/{}", url_key(&set_up.other_product).await?), None, None)
        .await?;

    announce(vec![set_up.product.id]).await?;

    for copy in &copies {
        let message = format!(
            "A copy of {} on {} kept the old price.",
            path_of(&copy.url),
            host_of(&copy.url)
        );
        set_up.bench.assert_page_not_cached(copy, &message).await?;
    }

    set_up
        .bench
        .assert_page_cached(
            &other_product_page,
            "A product whose price was not reindexed lost its cached page.",
        )
        .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_drop_the_pages_of_the_products_whose_prices_were_reindexed_everywhere_and_leave_other_products_alone__d_7c5db9bc(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    assert_reindexed_product_pages_dropped(set_up, async |product_ids| {
        CatalogRulePricesReindexed {
            product_ids: Some(product_ids),
        }
        .dispatch()
        .await
    })
    .await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_drop_the_pages_of_the_products_whose_prices_were_reindexed_everywhere_and_leave_other_products_alone__d_2041889d(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    assert_reindexed_product_pages_dropped(set_up, async |product_ids| {
        ProductPricesReindexed {
            product_ids: Some(product_ids),
        }
        .dispatch()
        .await
    })
    .await
}

#[laravel::test]
async fn should_clear_every_page_when_every_product_price_was_reindexed(_app: Application) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let other_product_page = set_up
        .bench
        .cache_page(&format!("/{}", url_key(&set_up.other_product).await?), None, None)
        .await?;

    ProductPricesReindexed { product_ids: None }.dispatch().await?;

    set_up
        .bench
        .assert_page_not_cached(
            &other_product_page,
            "A full price reindex left a page with a price that may have changed.",
        )
        .await
}

#[laravel::test]
async fn should_clear_every_page_when_more_products_than_the_per_product_limit_were_reindexed(
    _app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;

    let other_product_page = set_up
        .bench
        .cache_page(&format!("/{}", url_key(&set_up.other_product).await?), None, None)
        .await?;

    let first = set_up.other_product.id + 1;
    let unrelated_ids: Vec<u32> = (first..=first + PER_PRODUCT_FORGET_LIMIT).collect();

    CatalogRulePricesReindexed {
        product_ids: Some(unrelated_ids),
    }
    .dispatch()
    .await?;

    set_up
        .bench
        .assert_page_not_cached(
            &other_product_page,
            "A reindex too wide to walk product by product left a page with a price that may have changed.",
        )
        .await
}

// Reindex Announcements

#[laravel::test(app = app_recording_catalog_rule_reindex_announcements)]
async fn should_announce_a_saved_catalog_rule_only_after_the_prices_of_its_products_are_reindexed(
    app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;
    let product_id = set_up.product.id;

    let catalog_rule = create!(CatalogRule::factory() { status: false }).await?;

    let customer_group_id = CustomerGroup::query()
        .first()
        .await?
        .expect("a customer group is seeded")
        .id;
    create!(CatalogRuleProduct {
        catalog_rule_id: catalog_rule.id,
        product_id: product_id,
        customer_group_id: customer_group_id,
        channel_id: default_channel().await?.id,
    })
    .await?;

    let sequence = record_reindex_steps(&app).await;

    UpdateCreateCatalogRuleIndex { catalog_rule }.handle().await?;

    assert_eq!(
        sequence.entries(),
        vec![
            json!(["before", [[product_id]]]),
            json!(["reindex"]),
            json!(["after", [[product_id]]]),
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_catalog_rule_reindex_announcements)]
async fn should_announce_a_removed_catalog_rule_only_after_the_prices_of_its_products_are_reindexed(
    app: Application,
) -> laravel::Result<()> {
    let set_up = set_up().await?;
    let product_id = set_up.product.id;

    let sequence = record_reindex_steps(&app).await;

    DeleteCatalogRuleIndex {
        product_ids: vec![product_id],
    }
    .handle()
    .await?;

    assert_eq!(
        sequence.entries(),
        vec![
            json!(["before", [[product_id]]]),
            json!(["reindex"]),
            json!(["after", [[product_id]]]),
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_product_price_reindex_announcements)]
async fn should_announce_a_full_price_reindex_after_it_runs_without_product_ids(
    app: Application,
) -> laravel::Result<()> {
    let _set_up = set_up().await?;

    let sequence = record_reindex_steps(&app).await;

    PriceIndexer.reindex_full().await?;

    let entries = sequence.entries();
    assert_eq!(entries.first(), Some(&json!(["before", []])));
    assert_eq!(entries.last(), Some(&json!(["after", []])));
    assert!(entries.contains(&json!(["reindex"])));

    Ok(())
}

#[laravel::test(app = app_recording_product_price_reindex_announcements)]
async fn should_announce_a_selective_price_reindex_after_it_runs_with_the_ids_it_reindexed(
    app: Application,
) -> laravel::Result<()> {
    let _set_up = set_up().await?;

    let sequence = record_reindex_steps(&app).await;

    PriceIndexer.reindex_selective().await?;

    let entries = sequence.entries();
    let after = entries.last().expect("the reindex was announced");

    assert_eq!(entries.first(), Some(&json!(["before", []])));
    assert_eq!(after[0], json!("after"));
    assert_eq!(after[1].as_array().map(Vec::len), Some(1));
    assert!(after[1][0].is_array());

    Ok(())
}
