//! Port of `packages/Webkul/Sales/src/Models/Shipment.php`.

use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{Order, ShipmentItem};

#[model]
pub struct Shipment {
    pub id: u32,
    pub status: Option<String>,
    pub total_qty: Option<i32>,
    pub total_weight: Option<Decimal>,
    pub carrier_code: Option<String>,
    pub carrier_title: Option<String>,
    pub track_number: Option<String>,
    #[default]
    pub email_sent: bool,
    pub customer_id: Option<u32>,
    pub customer_type: Option<String>,
    pub order_id: u32,
    pub order_address_id: Option<u32>,
    pub inventory_source_id: Option<u32>,
    pub inventory_source_name: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[has_many]
    pub items: HasMany<ShipmentItem>,
}

/// Port of `packages/Webkul/Sales/src/Database/Factories/ShipmentFactory.php`; the caller gives
/// the order.
#[factory(Shipment)]
pub struct ShipmentFactory;

impl ShipmentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Shipment> {
        create!(Shipment {
            total_qty: fake.number(1..=20),
            ..
        })
    }
}
