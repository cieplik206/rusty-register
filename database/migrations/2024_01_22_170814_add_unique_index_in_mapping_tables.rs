// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2024_01_22_170814_add_unique_index_in_mapping_tables.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("product_categories", |table| {
            table.unique(["product_id", "category_id"]).name("product_categories_product_id_category_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_relations", |table| {
            table.unique(["parent_id", "child_id"]).name("product_relations_parent_id_child_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_cross_sells", |table| {
            table.unique(["parent_id", "child_id"]).name("product_cross_sells_parent_id_child_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_up_sells", |table| {
            table.unique(["parent_id", "child_id"]).name("product_up_sells_parent_id_child_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_grouped_products", |table| {
            table.unique(["product_id", "associated_product_id"]).name("grouped_products_product_id_associated_product_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_bundle_option_translations", |table| {
            table.string("label").nullable().change();
            table.unique(["locale", "label", "product_bundle_option_id"]).name("bundle_option_translations_locale_label_bundle_option_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_bundle_option_products", |table| {
            table.unique(["product_id", "product_bundle_option_id"]).name("bundle_option_products_product_id_bundle_option_id_unique");
        })
        .await?;

    tx.schema()
        .alter("product_super_attributes", |table| {
            table.unique(["product_id", "attribute_id"]).name("product_super_attributes_product_id_attribute_id_unique");
        })
        .await?;

    Ok(())
}
