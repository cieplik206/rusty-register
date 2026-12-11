use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("product_card_families", |table| {
            table.increments("id");
            table.jsonb("labels");
            table.boolean("order_verified").default("true");
        })
        .await?;
    tx.schema()
        .create("product_card_family_members", |table| {
            table.increments("id");
            table.integer("family_id").unsigned();
            table.integer("product_id").unsigned();
            table.integer("position").unsigned().default("0");
            table.jsonb("labels");
            table.string("image_path").nullable();
            table.jsonb("sibling_ids").nullable();
            table.unique(["product_id"]);
            table.index(["family_id", "position"]);
            table
                .foreign(["family_id"])
                .references("product_card_families", ["id"])
                .cascade_on_delete();
            table
                .foreign(["product_id"])
                .references("products", ["id"])
                .cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("product_size_charts", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.jsonb("tables");
            table.unique(["product_id"]);
            table
                .foreign(["product_id"])
                .references("products", ["id"])
                .cascade_on_delete();
        })
        .await?;
    tx.schema()
        .create("product_listed_unavailable_variants", |table| {
            table.increments("id");
            table.integer("product_id").unsigned();
            table.unique(["product_id"]);
            table
                .foreign(["product_id"])
                .references("products", ["id"])
                .cascade_on_delete();
        })
        .await?;
    Ok(())
}
