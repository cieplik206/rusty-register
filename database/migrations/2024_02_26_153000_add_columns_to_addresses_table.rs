// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2024_02_26_153000_add_columns_to_addresses_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("addresses", |table| {
            table.integer("parent_address_id").unsigned().nullable().after("address_type");
            table.boolean("use_for_shipping").default(false).after("default_address");
            table.foreign(["parent_address_id"]).references("addresses", ["id"]).name("addresses_parent_address_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
