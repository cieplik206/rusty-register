use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(
        "CREATE TABLE product_sale_holds (
            product_id integer NOT NULL REFERENCES products(id) ON DELETE CASCADE,
            source text NOT NULL, reasons jsonb NOT NULL, held_at timestamptz NOT NULL DEFAULT now(),
            PRIMARY KEY (product_id, source)
        )",
    )
    .statement()
    .await?;
    Ok(())
}
