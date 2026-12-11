// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2023_06_27_163529_rename_product_review_images_to_product_review_attachments.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_review_images", |table| {
            table.string("type").default("image").change();
            table.string("mime_type").nullable().after("type");
        })
        .await?;

    tx.schema().rename("product_review_images", "product_review_attachments").await?;

    Ok(())
}
