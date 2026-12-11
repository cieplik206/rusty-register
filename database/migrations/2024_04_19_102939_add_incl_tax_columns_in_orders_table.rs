// Ported from packages/Webkul/Sales/src/Providers/../Database/Migrations/2024_04_19_102939_add_incl_tax_columns_in_orders_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("orders", |table| {
            table.decimal("shipping_tax_amount", 12, 4).default("0").after("base_shipping_discount_amount");
            table.decimal("base_shipping_tax_amount", 12, 4).default("0").after("shipping_tax_amount");
            table.decimal("shipping_tax_refunded", 12, 4).default("0").after("base_shipping_tax_amount");
            table.decimal("base_shipping_tax_refunded", 12, 4).default("0").after("shipping_tax_refunded");
            table.decimal("sub_total_incl_tax", 12, 4).default("0").after("base_shipping_tax_refunded");
            table.decimal("base_sub_total_incl_tax", 12, 4).default("0").after("sub_total_incl_tax");
            table.decimal("shipping_amount_incl_tax", 12, 4).default("0").after("base_sub_total_incl_tax");
            table.decimal("base_shipping_amount_incl_tax", 12, 4).default("0").after("shipping_amount_incl_tax");
        })
        .await?;

    tx.query("update orders set sub_total_incl_tax = sub_total + tax_amount, base_sub_total_incl_tax = base_sub_total + base_tax_amount, shipping_amount_incl_tax = shipping_amount, base_shipping_amount_incl_tax = base_shipping_amount").statement().await?;

    Ok(())
}
