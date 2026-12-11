//! Port of `packages/Webkul/Core/src/Models/CountryState.php`.

use laravel::model::model;

#[model]
pub struct CountryState {
    pub id: u32,
    pub country_id: Option<u32>,
    pub country_code: Option<String>,
    pub code: Option<String>,
    pub default_name: Option<String>,
}
