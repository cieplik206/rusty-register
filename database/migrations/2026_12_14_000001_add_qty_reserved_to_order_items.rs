use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_items", |table| {
            table.integer("qty_reserved").nullable();
        })
        .await?;
    tx.query("CREATE INDEX order_items_reserved_product ON order_items (product_id) WHERE qty_reserved > 0")
        .statement()
        .await?;
    Ok(())
}
