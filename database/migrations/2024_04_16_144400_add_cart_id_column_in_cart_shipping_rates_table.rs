// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2024_04_16_144400_add_cart_id_column_in_cart_shipping_rates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart_shipping_rates", |table| {
            table.integer("cart_id").unsigned().nullable();
            table.foreign(["cart_id"]).references("cart", ["id"]).name("cart_shipping_rates_cart_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
