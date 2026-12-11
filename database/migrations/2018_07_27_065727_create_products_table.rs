// Ported from packages/Webkul/Product/src/Providers/../Database/Migrations/2018_07_27_065727_create_products_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.increments("id");
            table.string("sku");
            table.unique("sku");
            table.string("type");
            table.integer("parent_id").unsigned().nullable();
            table.integer("attribute_family_id").unsigned().nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["attribute_family_id"]).references("attribute_families", ["id"]).name("products_attribute_family_id_foreign").restrict_on_delete();
        })
        .await?;

    tx.schema()
        .alter("products", |table| {
            table.foreign(["parent_id"]).references("products", ["id"]).name("products_parent_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("product_categories", |table| {
            table.integer("product_id").unsigned();
            table.integer("category_id").unsigned();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_categories_product_id_foreign").cascade_on_delete();
            table.foreign(["category_id"]).references("categories", ["id"]).name("product_categories_category_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("product_relations", |table| {
            table.integer("parent_id").unsigned();
            table.integer("child_id").unsigned();
            table.foreign(["parent_id"]).references("products", ["id"]).name("product_relations_parent_id_foreign").cascade_on_delete();
            table.foreign(["child_id"]).references("products", ["id"]).name("product_relations_child_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("product_super_attributes", |table| {
            table.integer("product_id").unsigned();
            table.integer("attribute_id").unsigned();
            table.foreign(["product_id"]).references("products", ["id"]).name("product_super_attributes_product_id_foreign").cascade_on_delete();
            table.foreign(["attribute_id"]).references("attributes", ["id"]).name("product_super_attributes_attribute_id_foreign").restrict_on_delete();
        })
        .await?;

    tx.schema()
        .create("product_up_sells", |table| {
            table.integer("parent_id").unsigned();
            table.integer("child_id").unsigned();
            table.foreign(["parent_id"]).references("products", ["id"]).name("product_up_sells_parent_id_foreign").cascade_on_delete();
            table.foreign(["child_id"]).references("products", ["id"]).name("product_up_sells_child_id_foreign").cascade_on_delete();
        })
        .await?;

    tx.schema()
        .create("product_cross_sells", |table| {
            table.integer("parent_id").unsigned();
            table.integer("child_id").unsigned();
            table.foreign(["parent_id"]).references("products", ["id"]).name("product_cross_sells_parent_id_foreign").cascade_on_delete();
            table.foreign(["child_id"]).references("products", ["id"]).name("product_cross_sells_child_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
