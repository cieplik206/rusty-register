//! Port of `packages/Webkul/Notification/src/Models/Notification.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Notification {
    pub id: u32,
    pub r#type: String,
    #[default]
    pub read: bool,
    pub order_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
