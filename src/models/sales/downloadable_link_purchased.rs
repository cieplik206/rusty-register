//! Port of `packages/Webkul/Sales/src/Models/DownloadableLinkPurchased.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "downloadable_link_purchased")]
pub struct DownloadableLinkPurchased {
    pub id: u32,
    pub product_name: Option<String>,
    pub name: Option<String>,
    pub url: Option<String>,
    pub file: Option<String>,
    pub file_name: Option<String>,
    pub r#type: String,
    #[default]
    pub download_bought: i32,
    #[default]
    pub download_used: i32,
    pub status: Option<String>,
    pub customer_id: u32,
    pub order_id: u32,
    pub order_item_id: u32,
    #[default]
    pub download_canceled: i32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
