// Ported from packages/Webkul/Core/src/Database/Migrations/2026_08_26_000001_rename_linkedin_social_login_config_code.php
use laravel::db::Transaction;

use crate::support::migrations::relocate_config;

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    relocate_config(
        "customer.settings.social_login.enable_linkedin-openid",
        "customer.settings.social_login.enable_linkedin",
    )
    .await
}
