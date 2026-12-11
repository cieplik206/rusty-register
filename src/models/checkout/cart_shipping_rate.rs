//! Port of `packages/Webkul/Checkout/src/Models/CartShippingRate.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Cart, CartAddress};

#[model]
pub struct CartShippingRate {
    pub id: u32,
    pub carrier: String,
    pub carrier_title: String,
    pub method: String,
    pub method_title: String,
    pub method_description: Option<String>,
    pub price: Option<f64>,
    pub base_price: Option<f64>,
    #[default]
    pub discount_amount: Decimal,
    #[default]
    pub base_discount_amount: Decimal,
    #[default]
    pub tax_percent: Decimal,
    #[default]
    pub tax_amount: Decimal,
    #[default]
    pub base_tax_amount: Decimal,
    #[default]
    pub price_incl_tax: Decimal,
    #[default]
    pub base_price_incl_tax: Decimal,
    pub applied_tax_rate: Option<String>,
    #[default]
    pub is_calculate_tax: bool,
    pub cart_address_id: Option<u32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub cart_id: Option<u32>,

    #[belongs_to]
    pub cart: BelongsTo<Option<Cart>>,
    #[belongs_to]
    pub cart_address: BelongsTo<Option<CartAddress>>,
}

/// Port of `packages/Webkul/Checkout/src/Database/Factories/CartShippingRateFactory.php`; the
/// caller gives the cart, the carrier and the method.
#[factory(CartShippingRate)]
pub struct CartShippingRateFactory;

impl CartShippingRateFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CartShippingRate> {
        create!(CartShippingRate {
            is_calculate_tax: true,
            discount_amount: Decimal::from(0),
            base_discount_amount: Decimal::from(0),
            created_at: laravel::now(),
            updated_at: laravel::now(),
            ..
        })
    }
}
