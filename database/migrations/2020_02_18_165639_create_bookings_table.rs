// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2020_02_18_165639_create_bookings_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("bookings", |table| {
            table.id();
            table.integer("product_id").unsigned().nullable();
            table.integer("order_item_id").unsigned().nullable();
            table.integer("order_id").unsigned().nullable();
            table.integer("qty").nullable().default("0");
            table.integer("from").nullable();
            table.integer("to").nullable();
            table.big_integer("booking_product_event_ticket_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["order_item_id"]).references("order_items", ["id"]).name("bookings_order_item_id_foreign").null_on_delete();
            table.foreign(["booking_product_event_ticket_id"]).references("booking_product_event_tickets", ["id"]).name("bookings_booking_product_event_ticket_id_foreign").null_on_delete();
            table.foreign(["order_id"]).references("orders", ["id"]).name("bookings_order_id_foreign").null_on_delete();
            table.foreign(["product_id"]).references("products", ["id"]).name("bookings_product_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
