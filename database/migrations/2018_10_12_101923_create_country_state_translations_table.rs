// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_10_12_101923_create_country_state_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("country_state_translations", |table| {
            table.increments("id");
            table.integer("country_state_id").unsigned();
            table.string("locale");
            table.text("default_name").nullable();
            table.foreign(["country_state_id"]).references("country_states", ["id"]).name("country_state_translations_country_state_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
