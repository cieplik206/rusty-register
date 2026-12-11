// Ported from packages/Webkul/DataTransfer/src/Providers/../Database/Migrations/2026_07_27_000001_add_image_source_to_imports_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("imports", |table| {
            table.string("image_source").default("directory").after("images_directory_path");
            table.string("images_archive_name").nullable().after("image_source");
        })
        .await?;

    Ok(())
}
