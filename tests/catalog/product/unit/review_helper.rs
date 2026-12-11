//! Port of `packages/Webkul/Product/tests/Unit/ReviewHelperTest.php`.
//!
//! The PHP test of deprecations installs an error handler around the call; Rust has no runtime
//! deprecation notices, so the port checks that the call completes without an error.

use app::models::product::{Product, ProductReview};
use app::product::review;
use laravel::model::create;
use laravel::testing::prelude::*;

/// `reviewOf($product, $rating, $status)`: a review of the rating and status on the product.
async fn review_of(product: &Product, rating: i32, status: &str) -> laravel::Result<ProductReview> {
    create!(ProductReview::factory() {
        product_id: product.id,
        rating: rating,
        status: status,
    })
    .await
}

// Average Rating

#[laravel::test]
async fn should_report_a_zero_average_for_a_product_with_no_reviews_at_all(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;

    assert_eq!(review::average_rating(&product).await?, "0.0");

    Ok(())
}

#[laravel::test]
async fn should_report_a_zero_average_when_every_review_is_still_pending(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;

    review_of(&product, 5, "pending").await?;

    assert_eq!(review::average_rating(&product).await?, "0.0");

    Ok(())
}

#[laravel::test]
async fn should_average_only_the_approved_reviews(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;

    review_of(&product, 4, "approved").await?;
    review_of(&product, 5, "approved").await?;
    review_of(&product, 1, "pending").await?;

    assert_eq!(review::average_rating(&product).await?, "4.5");

    Ok(())
}

#[laravel::test]
async fn should_raise_no_deprecation_for_a_product_with_no_approved_reviews(_app: Application) -> laravel::Result<()> {
    let product = Product::factory().create().await?;

    let raised = review::average_rating(&product).await.err();

    assert!(raised.is_none(), "{raised:?}");

    Ok(())
}
