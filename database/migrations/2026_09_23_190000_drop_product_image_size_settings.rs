// Ported from packages/Webkul/Core/src/Database/Migrations/2026_09_23_190000_drop_product_image_size_settings.php
use laravel::db::{self, Transaction, col};

const CODES: [&str; 9] = [
    "catalog.products.cache_small_image.width",
    "catalog.products.cache_small_image.height",
    "catalog.products.cache_small_image.url",
    "catalog.products.cache_medium_image.width",
    "catalog.products.cache_medium_image.height",
    "catalog.products.cache_medium_image.url",
    "catalog.products.cache_large_image.width",
    "catalog.products.cache_large_image.height",
    "catalog.products.cache_large_image.url",
];

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::table("core_config").filter(col("code").is_in(CODES)).delete().await?;

    Ok(())
}
