//! Port of `packages/Webkul/Product/src/Models/Product.php`.

use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::{
    ProductAttributeValue, ProductBundleOption, ProductDownloadableLink, ProductGroupedProduct, ProductInventory,
};
use crate::attribute::attributes::family_attributes;
use crate::models::category::Category;
use crate::models::core::Channel;
use crate::product::data::{attribute_value_for, product_channel_ids};

#[model]
pub struct Product {
    pub id: u32,
    pub sku: String,
    pub r#type: String,
    pub parent_id: Option<u32>,
    pub attribute_family_id: Option<u32>,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub attribute_values: HasMany<ProductAttributeValue>,
    #[has_many(foreign_key = "parent_id")]
    pub variants: HasMany<Product>,
    #[has_many]
    pub inventories: HasMany<ProductInventory>,
    #[has_many]
    pub grouped_products: HasMany<ProductGroupedProduct>,
    #[has_many]
    pub bundle_options: HasMany<ProductBundleOption>,
    #[has_many]
    pub downloadable_links: HasMany<ProductDownloadableLink>,
    #[belongs_to_many(table = "product_channels")]
    pub channels: BelongsToMany<Channel>,
    #[belongs_to_many(table = "product_categories")]
    pub categories: BelongsToMany<Category>,
}

impl Product {
    /// `$product->{$code}`: the value of one of the product's attributes in the requested channel
    /// and locale, as `Product::getAttribute` reads it from the product's attribute values.
    pub async fn attribute_value(&self, code: &str) -> laravel::Result<serde_json::Value> {
        let core = crate::support::core::load().await?;

        let Some(attribute) = family_attributes(self.attribute_family_id)
            .await?
            .into_iter()
            .find(|attribute| attribute.code == code)
        else {
            return Ok(serde_json::Value::Null);
        };

        let values = ProductAttributeValue::query()
            .filter(ProductAttributeValue::product_id.eq(self.id))
            .filter(ProductAttributeValue::attribute_id.eq(attribute.id))
            .order_by(ProductAttributeValue::id)
            .get()
            .await?;

        let channel = core.requested_channel_code();
        let locale = core.requested_locale_code_in_requested_channel();

        Ok(attribute_value_for(
            &values,
            &attribute,
            channel.as_deref(),
            Some(&locale),
            &core,
        ))
    }

    /// Port of `Webkul\Product\Models\Product::isAvailableInChannel`: whether the product is
    /// assigned to the channel, the current one when `None`.
    pub async fn is_available_in_channel(&self, channel_id: Option<u32>) -> laravel::Result<bool> {
        let channel_id = match channel_id {
            Some(channel_id) => Some(channel_id),
            None => crate::support::core::load()
                .await?
                .current_channel()
                .map(|channel| channel.id),
        };

        let Some(channel_id) = channel_id else {
            return Ok(false);
        };

        Ok(product_channel_ids(self.id).await?.contains(&channel_id))
    }
}

/// Port of `packages/Webkul/Product/src/Database/Factories/ProductFactory.php`.
#[factory(Product)]
pub struct ProductFactory;

impl ProductFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Product> {
        create!(Product {
            sku: fake.uuid().to_string(),
            r#type: "simple",
            attribute_family_id: 1u32,
        })
    }

    pub fn simple(self) -> Self {
        self.state(|product, _| product.r#type("simple"))
    }

    pub fn r#virtual(self) -> Self {
        self.state(|product, _| product.r#type("virtual"))
    }

    pub fn grouped(self) -> Self {
        self.state(|product, _| product.r#type("grouped"))
    }

    pub fn configurable(self) -> Self {
        self.state(|product, _| product.r#type("configurable"))
    }

    pub fn downloadable(self) -> Self {
        self.state(|product, _| product.r#type("downloadable"))
    }

    pub fn bundle(self) -> Self {
        self.state(|product, _| product.r#type("bundle"))
    }
}
