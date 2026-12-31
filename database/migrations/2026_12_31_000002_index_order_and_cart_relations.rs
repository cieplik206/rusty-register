use laravel::db::Transaction;

/// MySQL indexes every foreign key by itself, PostgreSQL does not, so reading one order scanned the
/// lines and addresses of all of them.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (table, column) in [
        ("addresses", "cart_id"),
        ("addresses", "customer_id"),
        ("addresses", "order_id"),
        ("cart", "customer_id"),
        ("cart_items", "cart_id"),
        ("cart_items", "parent_id"),
        ("cart_payment", "cart_id"),
        ("cart_shipping_rates", "cart_id"),
        ("invoice_items", "invoice_id"),
        ("invoices", "order_id"),
        ("notifications", "order_id"),
        ("order_comments", "order_id"),
        ("order_items", "order_id"),
        ("order_items", "parent_id"),
        ("order_payment", "order_id"),
        ("orders", "customer_id"),
        ("products", "parent_id"),
        ("refund_items", "order_item_id"),
        ("refunds", "order_id"),
        ("rma", "order_id"),
        ("shipment_items", "shipment_id"),
    ] {
        tx.schema()
            .alter(table, |table| {
                table.index([column]);
            })
            .await?;
    }
    Ok(())
}
