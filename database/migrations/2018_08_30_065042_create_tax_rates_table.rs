// Ported from packages/Webkul/Tax/src/Providers/../Database/Migrations/2018_08_30_065042_create_tax_rates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tax_rates", |table| {
            table.increments("id");
            table.string("identifier");
            table.unique("identifier");
            table.boolean("is_zip").default(false);
            table.string("zip_code").nullable();
            table.string("zip_from").nullable();
            table.string("zip_to").nullable();
            table.string("state");
            table.string("country");
            table.decimal("tax_rate", 12, 4);
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
