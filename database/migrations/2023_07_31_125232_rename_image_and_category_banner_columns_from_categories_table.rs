// Ported from packages/Webkul/Category/src/Providers/../Database/Migrations/2023_07_31_125232_rename_image_and_category_banner_columns_from_categories_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("categories", |table| {
            table.drop_column(["image", "category_banner"]);
        })
        .await?;

    tx.schema()
        .alter("categories", |table| {
            table.text("logo_path").nullable().after("position");
            table.text("banner_path").nullable().after("additional");
        })
        .await?;

    Ok(())
}
