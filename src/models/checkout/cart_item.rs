//! Port of `packages/Webkul/Checkout/src/Models/CartItem.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::Cart;
use crate::models::product::Product;

#[model]
pub struct CartItem {
    pub id: u32,
    #[default]
    pub quantity: u32,
    pub sku: Option<String>,
    pub r#type: Option<String>,
    pub name: Option<String>,
    pub coupon_code: Option<String>,
    #[default]
    pub weight: Decimal,
    #[default]
    pub total_weight: Decimal,
    #[default]
    pub base_total_weight: Decimal,
    #[default]
    pub price: Decimal,
    #[default]
    pub base_price: Decimal,
    pub custom_price: Option<Decimal>,
    #[default]
    pub total: Decimal,
    #[default]
    pub base_total: Decimal,
    pub tax_percent: Option<Decimal>,
    pub tax_amount: Option<Decimal>,
    pub base_tax_amount: Option<Decimal>,
    #[default]
    pub discount_percent: Decimal,
    #[default]
    pub discount_amount: Decimal,
    #[default]
    pub base_discount_amount: Decimal,
    #[default]
    pub price_incl_tax: Decimal,
    #[default]
    pub base_price_incl_tax: Decimal,
    #[default]
    pub total_incl_tax: Decimal,
    #[default]
    pub base_total_incl_tax: Decimal,
    pub applied_tax_rate: Option<String>,
    pub parent_id: Option<u32>,
    pub product_id: u32,
    pub cart_id: u32,
    pub tax_category_id: Option<u32>,
    pub applied_cart_rule_ids: Option<String>,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub cart: BelongsTo<Cart>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[has_many(foreign_key = "parent_id")]
    pub children: HasMany<CartItem>,
}

/// Port of `packages/Webkul/Checkout/src/Database/Factories/CartItemFactory.php`.
#[factory(CartItem)]
pub struct CartItemFactory;

impl CartItemFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CartItem> {
        create!(CartItem {
            quantity: 1u32,
            created_at: laravel::now(),
            updated_at: laravel::now(),
            ..
        })
    }

    /// `adjustProduct()`: one random price in every price and total column.
    pub fn adjust_product(self) -> Self {
        self.state(|item, fake| {
            let price = fake.decimal(0..=1000, 4);

            item.price(price.clone())
                .price_incl_tax(price.clone())
                .base_price(price.clone())
                .base_price_incl_tax(price.clone())
                .total(price.clone())
                .total_incl_tax(price.clone())
                .base_total(price.clone())
                .base_total_incl_tax(price)
        })
    }
}
