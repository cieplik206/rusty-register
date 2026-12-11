// Ported from packages/Webkul/BookingProduct/src/Providers/../Database/Migrations/2020_02_21_121201_create_booking_product_event_ticket_translations_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("booking_product_event_ticket_translations", |table| {
            table.id();
            table.big_integer("booking_product_event_ticket_id").unsigned();
            table.string("locale");
            table.text("name").nullable();
            table.text("description").nullable();
            table.unique(["booking_product_event_ticket_id", "locale"]).name("bpet_locale_unique");
            table.foreign(["booking_product_event_ticket_id"]).references("booking_product_event_tickets", ["id"]).name("bpet_translations_fk").cascade_on_delete();
        })
        .await?;

    Ok(())
}
