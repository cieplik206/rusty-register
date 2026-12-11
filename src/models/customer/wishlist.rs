//! Port of `packages/Webkul/Customer/src/Models/Wishlist.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil;

use super::Customer;
use crate::models::product::Product;

#[model(table = "wishlist_items")]
pub struct Wishlist {
    pub id: u32,
    pub channel_id: u32,
    pub product_id: u32,
    pub customer_id: u32,
    pub additional: Option<serde_json::Value>,
    pub moved_to_cart: Option<civil::Date>,
    pub shared: Option<bool>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub product: BelongsTo<Product>,
    #[belongs_to]
    pub customer: BelongsTo<Customer>,
}

/// Port of `packages/Webkul/Customer/src/Database/Factories/CustomerWishlistFactory.php`, whose
/// definition is empty: the caller gives the channel, the customer and the product.
#[factory(Wishlist)]
pub struct WishlistFactory;

impl WishlistFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Wishlist> {
        create!(Wishlist { .. })
    }
}
