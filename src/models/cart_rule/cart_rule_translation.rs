//! Port of `packages/Webkul/CartRule/src/Models/CartRuleTranslation.php`.

use laravel::model::model;

#[model]
pub struct CartRuleTranslation {
    pub id: u32,
    pub locale: String,
    pub label: Option<String>,
    pub cart_rule_id: u32,
}
