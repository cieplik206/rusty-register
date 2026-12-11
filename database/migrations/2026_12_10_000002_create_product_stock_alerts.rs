use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_stock_alerts", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.integer("channel_id").unsigned();
            table.integer("customer_id").unsigned().nullable();
            table.string("email");
            table.string("locale");
            table.string("owner_token");
            table.string("status");
            table.string("delivery_token").nullable();
            table.timestamp("created_at");
            table.timestamp("updated_at");
            table.unique(["product_id", "channel_id", "email"]);
            table.index(["status", "product_id"]);
            table
                .foreign(["product_id"])
                .references("products", ["id"])
                .cascade_on_delete();
            table
                .foreign(["channel_id"])
                .references("channels", ["id"])
                .cascade_on_delete();
            table
                .foreign(["customer_id"])
                .references("customers", ["id"])
                .cascade_on_delete();
        })
        .await?;
    Ok(())
}
