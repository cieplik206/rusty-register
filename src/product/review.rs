//! Port of `packages/Webkul/Product/src/Helpers/Review.php`.

use crate::models::product::{Product, ProductReview};
use crate::support::php;

/// Port of `Webkul\Product\Helpers\Review::getAverageRating`: the average of the product's
/// approved ratings with one decimal, `0.0` without any.
pub async fn average_rating(product: &Product) -> laravel::Result<String> {
    let ratings: Vec<f64> = ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq("approved"))
        .get()
        .await?
        .into_iter()
        .map(|review| f64::from(review.rating))
        .collect();

    let average = if ratings.is_empty() {
        0.0
    } else {
        ratings.iter().sum::<f64>() / ratings.len() as f64
    };

    Ok(php::number_format((average * 100.0).round() / 100.0, 1, ".", ","))
}

/// Port of `Review::getTotalReviews`: how many of the product's reviews are approved.
pub async fn total_reviews(product: &Product) -> laravel::Result<u64> {
    ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq("approved"))
        .count()
        .await
}

/// Port of `Review::getTotalRating`: the sum of the product's approved ratings.
pub async fn total_rating(product: &Product) -> laravel::Result<i64> {
    Ok(ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq("approved"))
        .get()
        .await?
        .into_iter()
        .map(|review| i64::from(review.rating))
        .sum())
}

/// Port of `Review::getTotalFeedback`: the sum of the approved ratings when the review summary
/// counts stars, else how many reviews are approved.
pub async fn total_feedback(product: &Product) -> laravel::Result<i64> {
    let summary = crate::support::core::load()
        .await?
        .config_str("catalog.products.review.summary");

    if summary == "star_counts" {
        total_rating(product).await
    } else {
        Ok(i64::try_from(total_reviews(product).await?).unwrap_or(i64::MAX))
    }
}

/// Port of `Review::getPercentageRating`: the share of the approved reviews giving each rating,
/// from five stars down to one, rounded to whole percents.
pub async fn percentage_rating(product: &Product) -> laravel::Result<Vec<(i32, i64)>> {
    let approved = ProductReview::query()
        .filter(ProductReview::product_id.eq(product.id))
        .filter(ProductReview::status.eq("approved"))
        .get()
        .await?;

    let total_reviews = approved.len() as f64;

    Ok((1..=5)
        .rev()
        .map(|stars| {
            // `getReviewsWithRatings`: how many approved reviews give the rating.
            let total = approved.iter().filter(|review| review.rating == stars).count();

            let percentage = if total == 0 {
                0
            } else {
                php::round((total as f64 / total_reviews) * 100.0, 0) as i64
            };

            (stars, percentage)
        })
        .collect())
}
