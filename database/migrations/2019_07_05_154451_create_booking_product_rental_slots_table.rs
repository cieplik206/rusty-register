// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_05_154451_create_booking_product_rental_slots_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_rental_slots", |table| {
            table.id();
            table.integer("booking_product_id").unsigned();
            table.string("renting_type");
            table.decimal("daily_price", 12, 4).nullable().default("0");
            table.decimal("hourly_price", 12, 4).nullable().default("0");
            table.boolean("same_slot_all_days").nullable();
            table.jsonb("slots").nullable();
            table.foreign(["booking_product_id"]).references("booking_products", ["id"]).name("booking_product_rental_slots_booking_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
