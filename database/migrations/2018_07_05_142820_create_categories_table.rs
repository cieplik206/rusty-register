// Ported from packages/Webkul/Category/src/Providers/../Database/Migrations/2018_07_05_142820_create_categories_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.increments("id");
            table.integer("position").default("0");
            table.string("image").nullable();
            table.string("category_banner").nullable();
            table.boolean("status").default(false);
            table.string("display_mode").nullable().default("products_and_description");
            table.integer("_lft").unsigned().default("0");
            table.integer("_rgt").unsigned().default("0");
            table.integer("parent_id").unsigned().nullable();
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.index(["_lft", "_rgt", "parent_id"]).name("categories__lft__rgt_parent_id_index");
        })
        .await?;

    Ok(())
}
