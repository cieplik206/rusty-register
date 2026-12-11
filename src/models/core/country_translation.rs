//! Port of `packages/Webkul/Core/src/Models/CountryTranslation.php`.

use laravel::model::model;

#[model]
pub struct CountryTranslation {
    pub id: u32,
    pub country_id: u32,
    pub locale: String,
    pub name: Option<String>,
}
