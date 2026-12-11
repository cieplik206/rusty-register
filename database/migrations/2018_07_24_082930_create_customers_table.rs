// Ported from packages/Webkul/Customer/src/Providers/../Database/Migrations/2018_07_24_082930_create_customers_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("customers", |table| {
            table.increments("id");
            table.string("first_name");
            table.string("last_name");
            table.string("gender").length(50).nullable();
            table.date("date_of_birth").nullable();
            table.string("email").nullable();
            table.unique("email");
            table.string("phone").nullable();
            table.unique("phone");
            table.string("image").nullable();
            table.tiny_integer("status").default("1");
            table.string("password").nullable();
            table.string("api_token").length(80).nullable();
            table.unique("api_token");
            table.integer("customer_group_id").unsigned().nullable();
            table.boolean("subscribed_to_news_letter").default(false);
            table.boolean("is_verified").default(false);
            table.tiny_integer("is_suspended").unsigned().default("0");
            table.string("token").nullable();
            table.text("notes").nullable();
            table.string("remember_token").length(100).nullable();
            table.timestamp("created_at").precision(0).nullable();
            table.timestamp("updated_at").precision(0).nullable();
            table.foreign(["customer_group_id"]).references("customer_groups", ["id"]).name("customers_customer_group_id_foreign").null_on_delete();
        })
        .await?;

    Ok(())
}
