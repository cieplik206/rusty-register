// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_07_20_054542_create_currency_exchange_rates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("currency_exchange_rates", |table| {
            table.increments("id");
            table.decimal("rate", 24, 12);
            table.integer("target_currency").unsigned();
            table.unique("target_currency");
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["target_currency"]).references("currencies", ["id"]).name("currency_exchange_rates_target_currency_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
