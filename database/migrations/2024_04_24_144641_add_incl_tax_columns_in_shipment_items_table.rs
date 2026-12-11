// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2024_04_24_144641_add_incl_tax_columns_in_shipment_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("shipment_items", |table| {
            table.decimal("price_incl_tax", 12, 4).default("0").after("base_total");
            table.decimal("base_price_incl_tax", 12, 4).default("0").after("price_incl_tax");
        })
        .await?;

    tx.query("update shipment_items set price_incl_tax = price, base_price_incl_tax = base_price").statement().await?;

    Ok(())
}
