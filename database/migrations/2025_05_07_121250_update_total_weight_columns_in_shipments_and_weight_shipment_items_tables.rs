// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2025_05_07_121250_update_total_weight_columns_in_shipments_and_weight_shipment_items_tables.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("shipments", |table| {
            table.decimal("total_weight", 12, 4).nullable().change();
        })
        .await?;

    tx.schema()
        .alter("shipment_items", |table| {
            table.decimal("weight", 12, 4).nullable().change();
        })
        .await?;

    Ok(())
}
