//! Port of `packages/Webkul/Omnibus/tests/Feature/StorefrontTest.php`.

use app::models::omnibus::OmnibusPrice;
use app::product::repository;
use app::support::core;
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::json;

use super::{create_snapshot, set_omnibus_enabled};
use crate::support::product::create_simple_product;
use crate::support::route_with;

// Product Page Injection

#[laravel::test]
async fn should_render_the_shop_product_page_without_error_when_omnibus_is_enabled(
    app: Application,
) -> laravel::Result<()> {
    set_omnibus_enabled(true).await?;

    OmnibusPrice::query().delete().await?;

    let now: Timestamp = "2026-04-16T12:00:00Z".parse()?;
    app.travel_to(now);

    let product = create_simple_product(json!({})).await?;
    let url_key = product
        .attribute_value("url_key")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned();

    create_snapshot(product.id, 99.00, now.minus(10.days())).await?;

    let core = core::load().await?;
    let channel = core.current_channel().map(|channel| channel.code.clone());
    let locale = core.current_locale().map(|locale| locale.code.clone());
    repository::update(
        json!({
            "channel": channel,
            "locale": locale,
            "status": 1,
            "visible_individually": 1,
            "url_key": url_key,
            "price": 150.00,
            "special_price": 80.00,
            "special_price_from": now.minus(1.days()).format("%Y-%m-%d %H:%M:%S"),
        }),
        product.id,
    )
    .await?;

    app.get(route_with("shop.product_or_category.index", vec![url_key.into()]))
        .await
        .assert_ok();

    Ok(())
}
