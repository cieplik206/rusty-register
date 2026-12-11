//! Port of `packages/Webkul/Checkout/src/Models/CartPayment.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Cart;

#[model(table = "cart_payment")]
pub struct CartPayment {
    pub id: u32,
    pub method: String,
    pub method_title: Option<String>,
    pub cart_id: Option<u32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub cart: BelongsTo<Option<Cart>>,
}

/// Port of `packages/Webkul/Checkout/src/Database/Factories/CartPaymentFactory.php`; the caller
/// gives the cart and the method.
#[factory(CartPayment)]
pub struct CartPaymentFactory;

impl CartPaymentFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<CartPayment> {
        create!(CartPayment {
            created_at: laravel::now(),
            updated_at: laravel::now(),
            ..
        })
    }
}
