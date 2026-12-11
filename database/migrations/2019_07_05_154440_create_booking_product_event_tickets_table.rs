// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_05_154440_create_booking_product_event_tickets_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_event_tickets", |table| {
            table.id();
            table.integer("booking_product_id").unsigned();
            table.decimal("price", 12, 4).nullable().default("0");
            table.integer("qty").nullable().default("0");
            table.decimal("special_price", 12, 4).nullable();
            table.date_time("special_price_from").precision(0).nullable();
            table.date_time("special_price_to").precision(0).nullable();
            table.foreign(["booking_product_id"]).references("booking_products", ["id"]).name("booking_product_event_tickets_booking_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
