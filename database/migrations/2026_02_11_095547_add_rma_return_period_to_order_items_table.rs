// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2026_02_11_095547_add_rma_return_period_to_order_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_items", |table| {
            table.integer("rma_return_period").nullable().after("additional");
        })
        .await?;

    Ok(())
}
