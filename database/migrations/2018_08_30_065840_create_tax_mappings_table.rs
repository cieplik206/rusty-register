// Ported from packages/Webkul/Tax/src/Providers/../Database/Migrations/2018_08_30_065840_create_tax_mappings_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tax_categories_tax_rates", |table| {
            table.increments("id");
            table.integer("tax_category_id").unsigned();
            table.integer("tax_rate_id").unsigned();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.unique(["tax_category_id", "tax_rate_id"]).name("tax_map_index_unique");
            table.foreign(["tax_category_id"]).references("tax_categories", ["id"]).name("tax_categories_tax_rates_tax_category_id_foreign").cascade_on_delete();
            table.foreign(["tax_rate_id"]).references("tax_rates", ["id"]).name("tax_categories_tax_rates_tax_rate_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
