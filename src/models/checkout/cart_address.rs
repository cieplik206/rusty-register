//! Port of `packages/Webkul/Checkout/src/Models/CartAddress.php`: the `addresses` rows of type
//! `cart_billing` or `cart_shipping`, the addresses a cart is checked out with.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Cart;
use crate::models::customer::StateOf;
use crate::support::faker::{e164_phone_number, letters_only, numerify, safe_email};

#[model(table = "addresses")]
pub struct CartAddress {
    pub id: u32,
    pub address_type: String,
    pub parent_address_id: Option<u32>,
    pub customer_id: Option<u32>,
    pub cart_id: Option<u32>,
    pub order_id: Option<u32>,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<String>,
    pub company_name: Option<String>,
    pub address: String,
    pub city: String,
    pub state: Option<String>,
    pub country: Option<String>,
    pub postcode: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub vat_id: Option<String>,
    #[default]
    pub default_address: bool,
    #[default]
    pub use_for_shipping: bool,
    pub additional: Option<serde_json::Value>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub cart: BelongsTo<Option<Cart>>,
}

impl CartAddress {
    pub const ADDRESS_TYPE_BILLING: &str = "cart_billing";
    pub const ADDRESS_TYPE_SHIPPING: &str = "cart_shipping";
}

/// Port of `packages/Webkul/Checkout/src/Database/Factories/CartAddressFactory.php`.
#[factory(CartAddress)]
pub struct CartAddressFactory;

impl CartAddressFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<CartAddress> {
        let country = fake.country_code();
        let fallback = (*fake.pick(&["Delhi", "Mumbai", "Kolkata", "Rajasthan"])).to_owned();

        create!(CartAddress {
            address: fake.street_address(),
            company_name: fake.company(),
            first_name: letters_only(&fake.first_name()),
            last_name: letters_only(&fake.last_name()),
            email: safe_email(fake),
            state: StateOf::new(fake, &country, fallback),
            country,
            city: fake.city(),
            postcode: numerify(fake, "######"),
            phone: e164_phone_number(fake),
            address_type: CartAddress::ADDRESS_TYPE_BILLING,
        })
    }
}
