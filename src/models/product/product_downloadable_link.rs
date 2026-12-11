//! Port of `packages/Webkul/Product/src/Models/ProductDownloadableLink.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Product, ProductDownloadableLinkTranslation};

#[model]
pub struct ProductDownloadableLink {
    pub id: u32,
    pub product_id: u32,
    pub url: Option<String>,
    pub file: Option<String>,
    pub file_name: Option<String>,
    pub r#type: String,
    #[default]
    pub price: Decimal,
    pub sample_url: Option<String>,
    pub sample_file: Option<String>,
    pub sample_file_name: Option<String>,
    pub sample_type: Option<String>,
    #[default]
    pub downloads: i32,
    pub sort_order: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many]
    pub translations: HasMany<ProductDownloadableLinkTranslation>,
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductDownloadableLinkFactory.php`.
#[factory(ProductDownloadableLink)]
pub struct ProductDownloadableLinkFactory;

impl ProductDownloadableLinkFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ProductDownloadableLink> {
        let filename = "ProductImageExampleForUpload.jpg";

        create!(ProductDownloadableLink {
            url: "",
            file: format!("/tests/_data/{filename}"),
            file_name: filename,
            r#type: "file",
            price: Decimal::from(0),
            downloads: fake.number(0..=9),
            created_at: laravel::now(),
            updated_at: laravel::now(),
            ..
        })
    }
}
