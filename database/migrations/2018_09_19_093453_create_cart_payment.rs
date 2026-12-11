// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2018_09_19_093453_create_cart_payment.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_payment", |table| {
            table.increments("id");
            table.string("method");
            table.string("method_title").nullable();
            table.integer("cart_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["cart_id"]).references("cart", ["id"]).name("cart_payment_cart_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
