//! Port of `packages/Webkul/Customer/src/Models/CustomerNote.php`.

use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Customer;

#[model]
pub struct CustomerNote {
    pub id: u64,
    pub customer_id: Option<u32>,
    pub note: String,
    #[default]
    pub customer_notified: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub customer: BelongsTo<Option<Customer>>,
}
