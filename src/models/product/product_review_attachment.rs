//! Port of `packages/Webkul/Product/src/Models/ProductReviewAttachment.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::ProductReview;

#[model]
pub struct ProductReviewAttachment {
    pub id: u32,
    pub review_id: u32,
    #[default]
    pub r#type: String,
    pub mime_type: Option<String>,
    pub path: String,

    #[belongs_to(foreign_key = "review_id")]
    pub review: BelongsTo<ProductReview>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductReviewAttachmentFactory.php`,
/// whose definition is empty: the caller gives the review and the file.
#[factory(ProductReviewAttachment)]
pub struct ProductReviewAttachmentFactory;

impl ProductReviewAttachmentFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<ProductReviewAttachment> {
        create!(ProductReviewAttachment { .. })
    }
}
