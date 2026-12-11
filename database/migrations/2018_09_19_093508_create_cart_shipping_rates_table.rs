// Ported from packages/Webkul/Checkout/src/Providers/../Database/Migrations/2018_09_19_093508_create_cart_shipping_rates_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("cart_shipping_rates", |table| {
            table.increments("id");
            table.string("carrier");
            table.string("carrier_title");
            table.string("method");
            table.string("method_title");
            table.string("method_description").nullable();
            table.double("price").nullable().default("0");
            table.double("base_price").nullable().default("0");
            table.decimal("discount_amount", 12, 4).default("0");
            table.decimal("base_discount_amount", 12, 4).default("0");
            table.boolean("is_calculate_tax").default(true);
            table.integer("cart_address_id").unsigned().nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
        })
        .await?;

    Ok(())
}
