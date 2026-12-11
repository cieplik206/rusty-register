//! Port of `packages/Webkul/SocialLogin/src/Models/CustomerSocialAccount.php`.

use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct CustomerSocialAccount {
    pub id: u32,
    pub customer_id: u32,
    pub provider_name: Option<String>,
    pub provider_id: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
