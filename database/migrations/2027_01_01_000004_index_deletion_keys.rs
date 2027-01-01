use laravel::db::Transaction;

/// Keys PostgreSQL looks up when a product, a customer or an order is deleted. Without them each deletion
/// reads the whole flat catalog, every address or every subscriber.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (table, column) in [
        ("addresses", "parent_address_id"),
        ("product_flat", "parent_id"),
        ("subscribers_list", "customer_id"),
    ] {
        tx.schema()
            .alter(table, |table| {
                table.index([column]);
            })
            .await?;
    }
    Ok(())
}
