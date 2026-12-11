//! Port of `packages/Webkul/Shop/tests/Feature/Product/ChannelVisibilityTest.php`.

use app::models::category::{Category, CategoryTranslation};
use app::models::product::Product;
use app::support::core;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::create_simple_product;
use crate::support::route_with;
use crate::support::shop::Shopper;

/// `$product->url_key`.
async fn url_key(product: &Product) -> laravel::Result<String> {
    match product.attribute_value("url_key").await? {
        Value::String(url_key) => Ok(url_key),
        other => Err(laravel::Error::msg(format!("The product has no url key: {other}"))),
    }
}

/// `$category->translate('en')->slug`.
async fn english_slug(category: &Category) -> laravel::Result<String> {
    Ok(CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .filter(CategoryTranslation::locale.eq("en"))
        .first_or_fail()
        .await?
        .slug)
}

/// `$product->channels()->detach()`.
async fn detach_channels(product: &Product) -> laravel::Result<()> {
    product.channels().sync(Vec::<u32>::new()).await?;

    Ok(())
}

// Products

#[laravel::test]
async fn should_render_a_product_assigned_to_the_current_channel(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![url_key(&product).await?.into()],
    ))
    .await
    .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_not_render_a_product_that_is_not_assigned_to_the_current_channel(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    detach_channels(&product).await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![url_key(&product).await?.into()],
    ))
    .await
    .assert_not_found();
    Ok(())
}

// Cart

#[laravel::test]
async fn should_add_a_product_assigned_to_the_current_channel_to_the_cart(app: Application) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    shop.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_not_add_a_product_that_is_not_assigned_to_the_current_channel_to_the_cart(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    detach_channels(&product).await?;

    shop.add_product_to_cart(product.id, 1, json!({}))
        .await
        .assert_bad_request();
    Ok(())
}

#[laravel::test]
async fn should_drop_a_cart_item_whose_product_is_no_longer_in_the_current_channel(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_simple_product(json!({})).await?;

    shop.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();

    detach_channels(&product).await?;

    shop.get_json(crate::support::route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.items", json!([]))
        .assert_json_path("data.items_count", 0);
    Ok(())
}

// Categories

#[laravel::test]
async fn should_render_a_category_that_sits_under_the_current_channel_root(app: Application) -> laravel::Result<()> {
    let root_category_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.root_category_id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    let category = create!(Category::factory().has_translations() {
        parent_id: root_category_id,
    })
    .await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![english_slug(&category).await?.into()],
    ))
    .await
    .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_not_render_a_category_that_sits_outside_the_current_channel_root(
    app: Application,
) -> laravel::Result<()> {
    let other_root = create!(Category::factory().has_translations() {
        parent_id: None::<u32>,
    })
    .await?;

    let category = create!(Category::factory().has_translations() {
        parent_id: other_root.id,
    })
    .await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![english_slug(&category).await?.into()],
    ))
    .await
    .assert_not_found();
    Ok(())
}
