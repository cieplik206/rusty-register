// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2024_04_19_135405_add_incl_tax_columns_in_cart_items_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart_items", |table| {
            table.decimal("price_incl_tax", 12, 4).default("0").after("base_discount_amount");
            table.decimal("base_price_incl_tax", 12, 4).default("0").after("price_incl_tax");
            table.decimal("total_incl_tax", 12, 4).default("0").after("base_price_incl_tax");
            table.decimal("base_total_incl_tax", 12, 4).default("0").after("total_incl_tax");
            table.string("applied_tax_rate").nullable().after("base_total_incl_tax");
        })
        .await?;

    tx.query("update cart_items set price_incl_tax = price, base_price_incl_tax = base_price, total_incl_tax = total, base_total_incl_tax = base_total").statement().await?;

    Ok(())
}
