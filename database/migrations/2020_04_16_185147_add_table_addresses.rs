// Ported from packages/Webkul/Core/src/Providers/../Database/Migrations/2020_04_16_185147_add_table_addresses.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("addresses", |table| {
            table.increments("id");
            table.string("address_type");
            table.integer("customer_id").unsigned().nullable().comment("null if guest checkout");
            table.integer("cart_id").unsigned().nullable().comment("only for cart_addresses");
            table.integer("order_id").unsigned().nullable().comment("only for order_addresses");
            table.string("first_name");
            table.string("last_name");
            table.string("gender").nullable();
            table.string("company_name").nullable();
            table.string("address1");
            table.string("address2").nullable();
            table.string("city");
            table.string("state").nullable();
            table.string("country").nullable();
            table.string("postcode").nullable();
            table.string("email").nullable();
            table.string("phone").nullable();
            table.string("vat_id").nullable();
            table.boolean("default_address").default(false).comment("only for customer_addresses");
            table.jsonb("additional").nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_id"]).references("customers", ["id"]).name("addresses_customer_id_foreign").cascade_on_delete();
            table.foreign(["cart_id"]).references("cart", ["id"]).name("addresses_cart_id_foreign").cascade_on_delete();
            table.foreign(["order_id"]).references("orders", ["id"]).name("addresses_order_id_foreign").cascade_on_delete();
        })
        .await?;

    Ok(())
}
