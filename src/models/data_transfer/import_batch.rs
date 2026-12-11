//! Port of `packages/Webkul/DataTransfer/src/Models/ImportBatch.php`.

use laravel::model::model;

#[model]
pub struct ImportBatch {
    pub id: u32,
    #[default]
    pub state: String,
    pub data: serde_json::Value,
    pub summary: Option<serde_json::Value>,
    pub import_id: u32,
}
