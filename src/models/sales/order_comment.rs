//! Port of `packages/Webkul/Sales/src/Models/OrderComment.php`.

use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Order;

#[model]
pub struct OrderComment {
    pub id: u32,
    pub order_id: Option<u32>,
    pub comment: String,
    #[default]
    pub customer_notified: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub order: BelongsTo<Option<Order>>,
}
