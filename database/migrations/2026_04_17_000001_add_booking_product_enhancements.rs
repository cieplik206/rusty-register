// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2026_04_17_000001_add_booking_product_enhancements.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("booking_products", |table| {
            table.boolean("allow_cancellation").default(true).after("available_to");
        })
        .await?;

    tx.schema()
        .alter("booking_product_default_slots", |table| {
            table.boolean("allow_slot_overlap").default(false).after("slots");
        })
        .await?;

    tx.schema()
        .alter("booking_product_appointment_slots", |table| {
            table.boolean("allow_slot_overlap").default(false).after("slots");
        })
        .await?;

    tx.schema()
        .alter("booking_product_table_slots", |table| {
            table.boolean("allow_slot_overlap").default(false).after("slots");
        })
        .await?;

    Ok(())
}
