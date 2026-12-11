//! Port of `packages/Webkul/Core/src/Models/CountryStateTranslation.php`.

use laravel::model::model;

#[model]
pub struct CountryStateTranslation {
    pub id: u32,
    pub country_state_id: u32,
    pub locale: String,
    pub default_name: Option<String>,
}
