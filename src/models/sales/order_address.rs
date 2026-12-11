//! Port of `packages/Webkul/Sales/src/Models/OrderAddress.php`: the `addresses` rows of type
//! `order_billing` or `order_shipping`, the addresses an order was placed with.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use super::Order;

#[model(table = "addresses")]
pub struct OrderAddress {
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
    pub order: BelongsTo<Option<Order>>,
}

impl OrderAddress {
    pub const ADDRESS_TYPE_SHIPPING: &str = "order_shipping";
    pub const ADDRESS_TYPE_BILLING: &str = "order_billing";
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/OrderAddressFactory.php`.
#[factory(OrderAddress)]
pub struct OrderAddressFactory;

impl OrderAddressFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<OrderAddress> {
        create!(OrderAddress {
            address_type: OrderAddress::ADDRESS_TYPE_BILLING,
            first_name: fake.first_name(),
            last_name: fake.last_name(),
            email: fake.email(),
            address: fake.street_address(),
            city: fake.city(),
            state: fake.state(),
            country: fake.country_code(),
            postcode: fake.postal_code(),
            phone: fake.phone_number(),
        })
    }

    /// The PHP state returns nothing (it builds the state and drops it), so the PHP suite never
    /// chains it; this one does what its name says.
    pub fn shipping(self) -> Self {
        self.state(|address, _| address.address_type(OrderAddress::ADDRESS_TYPE_SHIPPING))
    }
}
