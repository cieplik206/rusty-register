// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2024_04_23_133154_add_incl_tax_columns_in_cart_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("cart", |table| {
            table.decimal("shipping_amount", 12, 4).default("0").after("base_discount_amount");
            table.decimal("base_shipping_amount", 12, 4).default("0").after("shipping_amount");
            table.decimal("shipping_amount_incl_tax", 12, 4).default("0").after("base_shipping_amount");
            table.decimal("base_shipping_amount_incl_tax", 12, 4).default("0").after("shipping_amount_incl_tax");
            table.decimal("sub_total_incl_tax", 12, 4).default("0").after("base_shipping_amount_incl_tax");
            table.decimal("base_sub_total_incl_tax", 12, 4).default("0").after("sub_total_incl_tax");
        })
        .await?;

    tx.query("update cart set sub_total_incl_tax = sub_total + tax_total, base_sub_total_incl_tax = base_sub_total + base_tax_total").statement().await?;

    Ok(())
}
