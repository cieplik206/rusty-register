//! Port of `packages/Webkul/Product/src/Models/ProductReview.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::{Product, ProductReviewAttachment};

#[model]
pub struct ProductReview {
    pub id: u32,
    #[default]
    pub name: String,
    pub title: String,
    pub rating: i32,
    pub comment: Option<String>,
    pub status: String,
    pub product_id: u32,
    pub customer_id: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many(foreign_key = "review_id")]
    pub images: HasMany<ProductReviewAttachment>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductReviewFactory.php`.
#[factory(ProductReview)]
pub struct ProductReviewFactory;

impl ProductReviewFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductReview> {
        create!(ProductReview {
            title: fake.words(5),
            rating: fake.number(0..=10),
            status: "pending",
            comment: fake.sentence(),
            ..
        })
    }
}
