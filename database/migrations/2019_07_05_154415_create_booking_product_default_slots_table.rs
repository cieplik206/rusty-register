// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_05_154415_create_booking_product_default_slots_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_default_slots", |table| {
            table.id();
            table.integer("booking_product_id").unsigned();
            table.string("booking_type");
            table.integer("duration").nullable();
            table.integer("break_time").nullable();
            table.jsonb("slots").nullable();
            table.foreign(["booking_product_id"]).references("booking_products", ["id"]).name("booking_product_default_slots_booking_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
