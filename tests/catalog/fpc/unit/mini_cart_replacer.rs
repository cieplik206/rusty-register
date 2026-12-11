//! Port of `packages/Webkul/FPC/tests/Unit/MiniCartReplacerTest.php`.
//!
//! The PHP test stands the `Cart` facade up with a mock returning an unsaved cart whose items are
//! set in memory; here the replacer is handed the visitor's cart, saved with its items loaded.

use app::fpc::CachedPage;
use app::fpc::replacers::MiniCartReplacer;
use app::models::checkout::{Cart, CartItem};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;

/// `renderedMiniCartPage($seed)`: a rendered page carrying the seed the view wrote.
fn rendered_mini_cart_page(seed: &str) -> CachedPage {
    html_page(&format!("let miniCart = {seed};"))
}

/// `new Response($body, 200, ['Content-Type' => 'text/html'])`.
fn html_page(body: &str) -> CachedPage {
    CachedPage {
        status: 200,
        content_type: "text/html".into(),
        body: body.into(),
    }
}

/// `cartHolding($items)`: the visitor's cart, holding an item when `with_item`.
async fn cart_holding(with_item: bool) -> laravel::Result<Cart> {
    let mut cart = Cart::factory().create().await?;

    if with_item {
        let product = create_simple_product(json!({})).await?;
        create!(CartItem::factory() {
            cart_id: cart.id,
            product_id: product.id,
        })
        .await?;
    }

    cart.load(Cart::items).await?;

    Ok(cart)
}

// Mini Cart Seeding

#[laravel::test]
async fn should_seed_an_empty_cart_into_a_cached_page_when_the_visitor_has_no_items(
    _app: Application,
) -> laravel::Result<()> {
    let replacer = MiniCartReplacer;
    let cart = cart_holding(false).await?;

    let mut response = rendered_mini_cart_page("'<bagisto-response-cache-mini-cart>'");

    replacer.replace_in_cached_response(&mut response, Some(&cart));

    assert_eq!(response.body, r#"let miniCart = {"items_qty":0,"items":[]};"#);

    Ok(())
}

#[laravel::test]
async fn should_seed_nothing_into_a_cached_page_when_the_visitor_has_items_so_the_page_fetches_its_own_cart(
    _app: Application,
) -> laravel::Result<()> {
    let replacer = MiniCartReplacer;
    let cart = cart_holding(true).await?;

    let mut response = rendered_mini_cart_page("'<bagisto-response-cache-mini-cart>'");

    replacer.replace_in_cached_response(&mut response, Some(&cart));

    assert_eq!(response.body, "let miniCart = null;");

    Ok(())
}

#[laravel::test]
async fn should_hand_one_visitor_no_trace_of_another_visitor_s_cart(_app: Application) -> laravel::Result<()> {
    let replacer = MiniCartReplacer;
    let cart = cart_holding(true).await?;

    let mut response = rendered_mini_cart_page("'<bagisto-response-cache-mini-cart>'");

    replacer.replace_in_cached_response(&mut response, Some(&cart));

    assert!(!response.body.contains("bagisto-response-cache-mini-cart"));

    Ok(())
}

#[laravel::test]
async fn should_leave_a_response_carrying_no_marker_untouched(_app: Application) -> laravel::Result<()> {
    let replacer = MiniCartReplacer;
    let cart = cart_holding(false).await?;

    let mut response = html_page("nothing to replace here");

    replacer.replace_in_cached_response(&mut response, Some(&cart));

    assert_eq!(response.body, "nothing to replace here");

    Ok(())
}
