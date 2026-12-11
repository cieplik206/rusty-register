//! Port of `packages/Webkul/RMA/src/Models/RMARule.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "rma_rules")]
pub struct RMARule {
    pub id: u32,
    pub name: Option<String>,
    pub description: Option<String>,
    pub status: Option<bool>,
    pub return_period: Option<i32>,
    pub default: Option<bool>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
