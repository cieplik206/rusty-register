//! Port of `packages/Webkul/FPC/tests/Feature/EventSubscriptionTest.php`.
//!
//! `Event::getRawListeners()` has no counterpart in the framework, whose dispatcher keys listeners
//! by event type; the page cache's subscriptions are read from
//! [`app::fpc::listeners::subscriptions`] by the Bagisto event names, and each listener is named
//! by the path of its function.

use std::any::type_name_of_val;

use app::fpc::listeners::{
    self, category, channel, core_config, order, page, price, product, refund, review, section, url_rewrite,
};
use laravel::testing::prelude::*;

/// `expect(Event::getRawListeners()[$event] ?? [])->toContain([$listener, $method])`.
fn assert_subscribed(event: &str, listener: &str) {
    let registered = listeners::subscriptions(event);

    assert!(
        registered.iter().any(|registered| registered == listener),
        "{listener} is not subscribed to {event}: {registered:?}"
    );
}

// Listener Registration

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_product_created(_app: Application) {
    assert_subscribed("catalog.product.create.after", type_name_of_val(&product::after_create));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_product_updated(_app: Application) {
    assert_subscribed("catalog.product.update.after", type_name_of_val(&product::after_update));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_product_deleted(_app: Application) {
    assert_subscribed(
        "catalog.product.delete.before",
        type_name_of_val(&product::before_delete),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_category_created(_app: Application) {
    assert_subscribed(
        "catalog.category.create.after",
        type_name_of_val(&category::after_create),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_category_updated(_app: Application) {
    assert_subscribed(
        "catalog.category.update.after",
        type_name_of_val(&category::after_update),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_category_deleted(_app: Application) {
    assert_subscribed(
        "catalog.category.delete.before",
        type_name_of_val(&category::before_delete),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_product_prices_reindexed(_app: Application) {
    assert_subscribed(
        "catalog.product.price.reindex.after",
        type_name_of_val(&price::after_reindex),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_catalog_rule_prices_reindexed(_app: Application) {
    assert_subscribed(
        "promotions.catalog_rule.reindex.after",
        type_name_of_val(&price::after_reindex),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_review_updated(_app: Application) {
    assert_subscribed("customer.review.update.after", type_name_of_val(&review::after_update));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_review_deleted(_app: Application) {
    assert_subscribed(
        "customer.review.delete.before",
        type_name_of_val(&review::before_delete),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_order_placed(_app: Application) {
    assert_subscribed(
        "checkout.order.save.after",
        type_name_of_val(&order::after_cancel_or_create),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_order_cancelled(_app: Application) {
    assert_subscribed(
        "sales.order.cancel.after",
        type_name_of_val(&order::after_cancel_or_create),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_refund_saved(_app: Application) {
    assert_subscribed("sales.refund.save.after", type_name_of_val(&refund::after_create));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_page_updated(_app: Application) {
    assert_subscribed("cms.page.update.after", type_name_of_val(&page::after_update));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_page_deleted(_app: Application) {
    assert_subscribed("cms.page.delete.before", type_name_of_val(&page::before_delete));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_section_created(_app: Application) {
    assert_subscribed("section.create.after", type_name_of_val(&section::after_create));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_section_updated(_app: Application) {
    assert_subscribed("section.update.after", type_name_of_val(&section::after_update));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_section_deleted(_app: Application) {
    assert_subscribed("section.delete.before", type_name_of_val(&section::before_delete));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_channel_updated(_app: Application) {
    assert_subscribed("core.channel.update.after", type_name_of_val(&channel::after_update));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_configuration_saved(_app: Application) {
    assert_subscribed(
        "core.configuration.save.after",
        type_name_of_val(&core_config::after_update),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_url_rewrite_updated(_app: Application) {
    assert_subscribed(
        "marketing.search_seo.url_rewrites.update.after",
        type_name_of_val(&url_rewrite::after_update),
    );
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_subscribe_the_page_cache_to_the_event__dataset_url_rewrite_deleted(_app: Application) {
    assert_subscribed(
        "marketing.search_seo.url_rewrites.delete.before",
        type_name_of_val(&url_rewrite::before_delete),
    );
}
