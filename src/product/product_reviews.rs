//! Port of `packages/Webkul/Product/src/Repositories/ProductReviewRepository.php`.

use laravel::db;
use laravel::model::create;

use crate::models::product::ProductReview;
use crate::product::product_review_attachments::{self, ReviewAttachmentFile};

/// The `$data` array `createWithAttachments` takes: the review's columns and its uploads.
#[derive(Clone, Debug)]
pub struct NewReview {
    pub product_id: u32,
    pub customer_id: Option<u32>,
    pub name: String,
    pub title: String,
    pub comment: String,
    pub rating: i32,
    pub status: String,
    pub attachments: Vec<ReviewAttachmentFile>,
}

/// Port of `Webkul\Product\Repositories\ProductReviewRepository::createWithAttachments`: the
/// review and its attachments in one transaction, so an attachment that cannot be sanitized
/// leaves no review behind (an `InvalidInput` error).
pub async fn create_with_attachments(data: NewReview) -> laravel::Result<ProductReview> {
    db::transaction(async |_| {
        let review = create!(ProductReview {
            product_id: data.product_id,
            customer_id: data.customer_id.map(|id| id as i32),
            name: data.name.clone(),
            title: data.title.clone(),
            comment: data.comment.clone(),
            rating: data.rating,
            status: data.status.clone(),
        })
        .await?;

        product_review_attachments::upload(data.attachments.clone(), &review).await?;

        Ok(review)
    })
    .await
}
