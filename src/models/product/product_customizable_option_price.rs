//! Port of `packages/Webkul/Product/src/Models/ProductCustomizableOptionPrice.php`.

use laravel::model::model;
use laravel::numeric::Decimal;

#[model]
pub struct ProductCustomizableOptionPrice {
    pub id: u32,
    pub label: Option<String>,
    #[default]
    pub price: Decimal,
    pub product_customizable_option_id: u32,
    #[default]
    pub sort_order: i32,
}
