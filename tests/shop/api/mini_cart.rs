//! Port of `packages/Webkul/Shop/tests/Feature/API/MiniCartTest.php`.

use app::fpc;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::route;
use crate::support::shop::Shopper;

// Mini Cart

#[laravel::test]
async fn should_return_a_null_cart_without_recalculating_totals_when_the_cart_is_empty(
    app: Application,
) -> laravel::Result<()> {
    Shopper::new(&app)
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data", Value::Null);
    Ok(())
}

#[laravel::test]
async fn should_seed_the_mini_cart_with_an_empty_cart_on_the_home_page_so_no_cart_request_is_made(
    app: Application,
) -> laravel::Result<()> {
    fpc::enable(false);

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(r#""items_qty":0"#);
    Ok(())
}

#[laravel::test]
async fn should_leave_a_marker_on_a_page_the_cache_will_store_so_one_visitor_cart_never_reaches_another(
    app: Application,
) -> laravel::Result<()> {
    fpc::enable(true);

    fpc::clear().await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html("let miniCart = '<bagisto-response-cache-mini-cart>'")
        .assert_dont_see_html(r#""items_qty":0"#);
    Ok(())
}
