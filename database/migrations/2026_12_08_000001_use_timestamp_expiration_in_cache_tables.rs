// laravel-rust's database cache store reads `expiration` as a timestamp, where Laravel's PHP
// migration stores it as an integer. The cached values and locks are disposable, so the tables are
// emptied rather than converted.
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("delete from cache").statement().await?;
    tx.query("delete from cache_locks").statement().await?;

    for table in ["cache", "cache_locks"] {
        tx.schema()
            .alter(table, |table| {
                table.drop_column("expiration");
            })
            .await?;

        tx.schema()
            .alter(table, |table| {
                table.timestamp("expiration").index();
            })
            .await?;
    }

    Ok(())
}
