//! Port of `packages/Webkul/Product/src/Models/ProductFlat.php`.

use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::civil;

#[model(table = "product_flat")]
pub struct ProductFlat {
    pub id: u32,
    pub sku: String,
    pub r#type: Option<String>,
    pub product_number: Option<String>,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub url_key: Option<String>,
    pub new: Option<bool>,
    pub featured: Option<bool>,
    pub status: Option<bool>,
    pub meta_title: Option<String>,
    pub meta_keywords: Option<String>,
    pub meta_description: Option<String>,
    pub price: Option<Decimal>,
    pub special_price: Option<Decimal>,
    pub special_price_from: Option<civil::Date>,
    pub special_price_to: Option<civil::Date>,
    pub weight: Option<Decimal>,
    pub quantity: Option<i32>,
    pub images_count: Option<i32>,
    pub manage_stock: Option<bool>,
    pub base_image: Option<String>,
    pub category_name: Option<String>,
    pub attribute_family_name: Option<String>,
    pub created_at: Option<Timestamp>,
    pub locale: Option<String>,
    pub channel: Option<String>,
    pub attribute_family_id: Option<u32>,
    pub product_id: u32,
    pub updated_at: Option<Timestamp>,
    pub parent_id: Option<u32>,
    pub visible_individually: Option<bool>,
}
