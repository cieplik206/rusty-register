// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2024_04_23_150945_add_incl_tax_columns_in_cart_shipping_rates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart_shipping_rates", |table| {
            table.decimal("tax_percent", 12, 4).default("0").after("base_discount_amount");
            table.decimal("tax_amount", 12, 4).default("0").after("tax_percent");
            table.decimal("base_tax_amount", 12, 4).default("0").after("tax_amount");
            table.decimal("price_incl_tax", 12, 4).default("0").after("base_tax_amount");
            table.decimal("base_price_incl_tax", 12, 4).default("0").after("price_incl_tax");
            table.string("applied_tax_rate").nullable().after("base_price_incl_tax");
        })
        .await?;

    tx.query("update cart_items set price_incl_tax = price, base_price_incl_tax = base_price").statement().await?;

    Ok(())
}
