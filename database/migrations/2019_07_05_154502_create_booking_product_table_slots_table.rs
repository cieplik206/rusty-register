// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_05_154502_create_booking_product_table_slots_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_table_slots", |table| {
            table.id();
            table.integer("booking_product_id").unsigned();
            table.string("price_type");
            table.integer("guest_limit").default("0");
            table.integer("duration");
            table.integer("break_time");
            table.integer("prevent_scheduling_before");
            table.boolean("same_slot_all_days").nullable();
            table.jsonb("slots").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["booking_product_id"]).references("booking_products", ["id"]).name("booking_product_table_slots_booking_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
