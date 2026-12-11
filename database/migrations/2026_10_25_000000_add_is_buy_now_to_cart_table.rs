// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2026_10_25_000000_add_is_buy_now_to_cart_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart", |table| {
            table.boolean("is_buy_now").nullable().default(false).after("is_active");
        })
        .await?;

    Ok(())
}
