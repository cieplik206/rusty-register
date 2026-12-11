//! Port of `packages/Webkul/Core/src/Models/Country.php`.

use laravel::model::model;

#[model]
pub struct Country {
    pub id: u32,
    pub code: String,
    pub name: String,
}
