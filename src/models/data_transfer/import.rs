//! Port of `packages/Webkul/DataTransfer/src/Models/Import.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Import {
    pub id: u32,
    #[default]
    pub state: String,
    #[default]
    pub process_in_queue: bool,
    pub r#type: String,
    pub action: String,
    pub validation_strategy: String,
    #[default]
    pub allowed_errors: i32,
    #[default]
    pub processed_rows_count: i32,
    #[default]
    pub invalid_rows_count: i32,
    #[default]
    pub errors_count: i32,
    pub errors: Option<serde_json::Value>,
    pub field_separator: String,
    pub file_path: String,
    pub images_directory_path: Option<String>,
    #[default]
    pub image_source: String,
    pub images_archive_name: Option<String>,
    pub error_file_path: Option<String>,
    pub summary: Option<serde_json::Value>,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
