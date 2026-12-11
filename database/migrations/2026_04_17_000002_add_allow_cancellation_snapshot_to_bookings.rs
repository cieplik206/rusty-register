// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2026_04_17_000002_add_allow_cancellation_snapshot_to_bookings.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("bookings", |table| {
            table.boolean("allow_cancellation").default(true).after("to");
        })
        .await?;

    Ok(())
}
