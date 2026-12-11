// Ported from packages/Webkul/CatalogRule/src/Providers/../Database/Migrations/2019_12_03_184613_create_catalog_rules_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("catalog_rules", |table| {
            table.increments("id");
            table.string("name").nullable();
            table.string("description").nullable();
            table.date("starts_from").nullable();
            table.date("ends_till").nullable();
            table.boolean("status").default(false);
            table.tiny_integer("condition_type").default("1");
            table.jsonb("conditions").nullable();
            table.boolean("end_other_rules").default(false);
            table.string("action_type").nullable();
            table.decimal("discount_amount", 12, 4).default("0");
            table.integer("sort_order").unsigned().default("0");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
