//! Port of `packages/Webkul/DataGrid/src/Models/SavedFilter.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "datagrid_saved_filters")]
pub struct SavedFilter {
    pub id: u64,
    pub user_id: u32,
    pub name: String,
    pub src: String,
    pub applied: serde_json::Value,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
