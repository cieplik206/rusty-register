// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2026_08_10_000001_add_derived_columns_in_product_flat_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_flat", |table| {
            table.integer("quantity").nullable().after("weight");
            table.integer("images_count").default("0").after("quantity");
            table.boolean("manage_stock").nullable().after("images_count");
            table.string("base_image").nullable().after("manage_stock");
            table.text("category_name").nullable().after("base_image");
            table.string("attribute_family_name").nullable().after("category_name");
        })
        .await?;

    Ok(())
}
