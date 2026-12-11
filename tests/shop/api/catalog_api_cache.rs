//! Port of `packages/Webkul/Shop/tests/Feature/API/CatalogApiCacheTest.php`.
//!
//! The wiring dataset checks `EventServiceProvider::listens()` in PHP; the Rust listeners are
//! registered by `#[listener]`, so each row dispatches its event and checks the catalog version
//! was bumped, which is what the wiring is for.

use app::events::{
    CatalogRulePricesReindexed, CategoryCreated, CategoryDeleting, CategoryUpdated, OrderCanceled, OrderSaved,
    ProductCreated, ProductDeleting, ProductPricesReindexed, ProductUpdated, RefundSaved, ReviewDeleting,
    ReviewUpdated,
};
use app::models::category::Category;
use app::models::product::ProductReview;
use app::models::sales::Refund;
use app::shop::catalog_api_cache::CatalogApiCache;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::{create_simple_product, default_channel};
use crate::support::route;
use crate::support::shop::Shopper;

// Versioning

#[laravel::test]
async fn should_increment_the_catalog_version_when_flushed(_app: Application) -> laravel::Result<()> {
    let cache = CatalogApiCache::default();

    let version = cache.version().await?;

    cache.flush().await?;

    assert_eq!(cache.version().await?, version + 1);
    Ok(())
}

#[laravel::test]
async fn should_count_every_flush_so_invalidations_are_not_collapsed(_app: Application) -> laravel::Result<()> {
    let cache = CatalogApiCache::default();

    let version = cache.version().await?;

    cache.flush().await?;
    cache.flush().await?;
    cache.flush().await?;

    assert_eq!(cache.version().await?, version + 3);
    Ok(())
}

#[laravel::test]
async fn should_cache_a_value_until_the_catalog_version_is_bumped(_app: Application) -> laravel::Result<()> {
    let cache = CatalogApiCache::default();

    let first: String = cache
        .remember("products", &json!({ "limit": 10 }), || async { Ok("first".to_owned()) })
        .await?;
    let second: String = cache
        .remember("products", &json!({ "limit": 10 }), || async {
            Ok("second".to_owned())
        })
        .await?;

    assert_eq!(first, "first");
    assert_eq!(second, "first");

    cache.flush().await?;

    let third: String = cache
        .remember("products", &json!({ "limit": 10 }), || async { Ok("third".to_owned()) })
        .await?;

    assert_eq!(third, "third");
    Ok(())
}

#[laravel::test]
async fn should_not_cache_catalog_responses_for_logged_in_customers(app: Application) -> laravel::Result<()> {
    let cache = CatalogApiCache::default();

    assert!(cache.should_cache());

    let customer = Shopper::new(&app).login_as_customer(None).await?;
    let cache = CatalogApiCache::new(Some(&customer), None);

    assert!(!cache.should_cache());

    let resolved: String = cache
        .remember("products", &json!({}), || async { Ok("fresh-each-time".to_owned()) })
        .await?;

    assert_eq!(resolved, "fresh-each-time");
    Ok(())
}

#[laravel::test]
async fn should_not_cache_a_catalog_response_whose_images_are_pinned_to_a_theme(
    _app: Application,
) -> laravel::Result<()> {
    let theme = default_channel().await?.theme;

    let cache = CatalogApiCache::new(None, theme.as_deref());

    assert!(!cache.should_cache());

    let first: String = cache
        .remember("products", &json!({ "limit": 10 }), || async { Ok("first".to_owned()) })
        .await?;
    assert_eq!(first, "first");

    let second: String = cache
        .remember("products", &json!({ "limit": 10 }), || async {
            Ok("second".to_owned())
        })
        .await?;
    assert_eq!(second, "second");
    Ok(())
}

// Invalidation

#[laravel::test]
async fn should_invalidate_the_catalog_cache_when_a_product_is_updated(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cache = CatalogApiCache::default();

    let version = cache.version().await?;

    ProductUpdated { product }.dispatch().await?;

    assert_eq!(cache.version().await?, version + 1);
    Ok(())
}

#[laravel::test]
async fn should_invalidate_the_catalog_cache_when_a_category_is_updated(_app: Application) -> laravel::Result<()> {
    let category = Category::factory().has_translations().create().await?;

    let cache = CatalogApiCache::default();

    let version = cache.version().await?;

    CategoryUpdated { category }.dispatch().await?;

    assert_eq!(cache.version().await?, version + 1);
    Ok(())
}

/// `it('should wire catalog cache invalidation for every event that can change a cached
/// listing')`, one test per event: dispatching the event flushes the catalog cache.
macro_rules! wires_catalog_cache_invalidation {
    ($name:ident, $event:expr) => {
        #[allow(non_snake_case)]
        #[laravel::test]
        async fn $name(_app: Application) -> laravel::Result<()> {
            let event = $event;

            let cache = CatalogApiCache::default();

            let version = cache.version().await?;

            event.dispatch().await?;

            assert_eq!(cache.version().await?, version + 1);
            Ok(())
        }
    };
}

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_product_create_after,
    ProductCreated {
        product: create_simple_product(json!({})).await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_product_update_after,
    ProductUpdated {
        product: create_simple_product(json!({})).await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_product_delete_before,
    ProductDeleting {
        product_id: create_simple_product(json!({})).await?.id
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_category_create_after,
    CategoryCreated {
        category: Category::factory().has_translations().create().await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_category_update_after,
    CategoryUpdated {
        category: Category::factory().has_translations().create().await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_category_delete_before,
    CategoryDeleting {
        category_id: Category::factory().has_translations().create().await?.id
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__catalog_product_price_52bcb45a,
    ProductPricesReindexed {
        product_ids: vec![create_simple_product(json!({})).await?.id]
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__promotions_catalog_ru_323e31ca,
    CatalogRulePricesReindexed {
        product_ids: vec![create_simple_product(json!({})).await?.id]
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__customer_review_update_after,
    ReviewUpdated {
        review: create!(ProductReview::factory() {
            product_id: create_simple_product(json!({})).await?.id,
        })
        .await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__customer_review_delete_before,
    ReviewDeleting {
        review_id: create!(ProductReview::factory() {
            product_id: create_simple_product(json!({})).await?.id,
        })
        .await?
        .id
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__checkout_order_save_after,
    OrderSaved {
        order: create_order(json!({}), vec![OrderItemEntry::default()], None).await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__sales_order_cancel_after,
    OrderCanceled {
        order: create_order(json!({}), vec![OrderItemEntry::default()], None).await?
    }
);

wires_catalog_cache_invalidation!(
    should_wire_catalog_cache_invalidation_for_every_event_that_can_change_a_cached_listing__sales_refund_save_after,
    RefundSaved {
        refund: create!(Refund::factory() {
            order_id: create_order(json!({}), vec![OrderItemEntry::default()], None).await?.id,
        })
        .await?
    }
);

// Cache Headers

#[laravel::test]
async fn should_send_a_public_cookie_varying_cache_control_header_on_the_products_listing_for_guests(
    app: Application,
) -> laravel::Result<()> {
    Shopper::new(&app)
        .get_json(route("shop.api.products.index"))
        .await
        .assert_ok()
        .assert_header("Cache-Control", "max-age=60, public")
        .assert_header("Vary", "Cookie");
    Ok(())
}

#[laravel::test]
async fn should_send_a_public_cookie_varying_cache_control_header_on_the_categories_listing_for_guests(
    app: Application,
) -> laravel::Result<()> {
    Shopper::new(&app)
        .get_json(route("shop.api.categories.index"))
        .await
        .assert_ok()
        .assert_header("Cache-Control", "max-age=60, public")
        .assert_header("Vary", "Cookie");
    Ok(())
}

#[laravel::test]
async fn should_send_a_private_cache_control_header_on_the_products_listing_for_customers(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    shopper
        .get_json(route("shop.api.products.index"))
        .await
        .assert_ok()
        .assert_header("Cache-Control", "no-cache, private");
    Ok(())
}
