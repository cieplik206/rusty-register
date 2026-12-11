// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2018_10_12_101803_create_country_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("country_translations", |table| {
            table.increments("id");
            table.integer("country_id").unsigned();
            table.string("locale");
            table.text("name").nullable();
            table.foreign(["country_id"]).references("countries", ["id"]).name("country_translations_country_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
