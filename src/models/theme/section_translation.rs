//! Port of `packages/Webkul/Theme/src/Models/SectionTranslation.php`.

use laravel::model::model;

#[model(table = "theme_section_translations")]
pub struct SectionTranslation {
    pub id: u32,
    pub section_id: u32,
    pub locale: String,
    pub options: Option<serde_json::Value>,
    pub draft_options: Option<serde_json::Value>,
}
