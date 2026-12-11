// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2019_07_02_180307_create_booking_products_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_products", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.string("type");
            table.integer("qty").nullable().default("0");
            table.string("location").nullable();
            table.boolean("show_location").default(false);
            table.boolean("available_every_week").nullable();
            table.date_time("available_from").precision(0).nullable();
            table.date_time("available_to").precision(0).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["product_id"]).references("products", ["id"]).name("booking_products_product_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
