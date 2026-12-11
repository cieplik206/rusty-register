// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_10_12_101913_create_country_states_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("country_states", |table| {
            table.increments("id");
            table.integer("country_id").unsigned().nullable();
            table.string("country_code").nullable();
            table.string("code").nullable();
            table.string("default_name").nullable();
            table.foreign(["country_id"]).references("countries", ["id"]).name("country_states_country_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
