// Ported from the Bagisto migration 2026_09_23_180000_move_storage_into_plural_directories.php
//
// The migration moves files and rewrites stored paths left by installs older than 2.5. A fresh
// install has nothing to move, so the port runs it as a guard: it refuses to continue when it
// finds legacy paths instead of leaving them unconverted.
use laravel::db::{self, Transaction, col};

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let legacy = LEGACY_PATHS.iter().map(|(table, column, prefix)| (table, column, prefix));

    for (table, column, prefix) in legacy {
        let found = db::table(*table)
            .filter(col(*column).starts_with(*prefix))
            .exists()
            .await?;

        if found {
            return Err(laravel::Error::msg(format!(
                "{table}.{column} holds legacy storage paths ({prefix}...) which this port cannot migrate yet"
            )));
        }
    }

    Ok(())
}

const LEGACY_PATHS: [(&str, &str, &str); 13] = [
    ("product_images", "path", "product/"),
    ("product_videos", "path", "product/"),
    ("product_attribute_values", "text_value", "product/"),
    ("categories", "logo_path", "category/"),
    ("categories", "banner_path", "category/"),
    ("channels", "logo", "channel/"),
    ("channels", "favicon", "channel/"),
    ("product_review_attachments", "path", "review/"),
    ("attribute_options", "swatch_value", "attribute_option/"),
    ("core_config", "value", "configuration/"),
    ("rma_images", "path", "rma/"),
    ("rma_messages", "attachment_path", "rma/"),
    ("product_downloadable_links", "file", "product_downloadable_links/"),
];
