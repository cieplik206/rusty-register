// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2025_09_05_000300_add_indexes_to_product_media_and_attributes.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_images", |table| {
            table.index(["product_id"]).name("prod_img_product_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_videos", |table| {
            table.index(["product_id"]).name("prod_vid_product_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_reviews", |table| {
            table.index(["product_id"]).name("prod_rev_product_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_inventory_indices", |table| {
            table.index(["product_id"]).name("prod_inv_product_id_idx");
        })
        .await?;

    tx.schema()
        .alter("product_attribute_values", |table| {
            table.index(["product_id"]).name("prod_attr_product_id_idx");
        })
        .await?;

    Ok(())
}
