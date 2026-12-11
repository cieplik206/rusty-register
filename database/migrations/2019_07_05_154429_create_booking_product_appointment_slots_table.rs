// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_05_154429_create_booking_product_appointment_slots_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_appointment_slots", |table| {
            table.id();
            table.integer("booking_product_id").unsigned();
            table.integer("duration").nullable();
            table.integer("break_time").nullable();
            table.boolean("same_slot_all_days").nullable();
            table.jsonb("slots").nullable();
            table.foreign(["booking_product_id"]).references("booking_products", ["id"]).name("booking_product_appointment_slots_booking_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
