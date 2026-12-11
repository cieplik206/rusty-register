// Ported from packages/Webkul/RMA/src/Database/Migrations/2026_06_24_000000_rename_received_package_rma_status.php
use laravel::db::{self, Transaction, col, values};

const RECEIVED_PACKAGE: i64 = 5;

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::table("rma_statuses")
        .filter(col("id").eq(RECEIVED_PACKAGE))
        .filter(col("title").eq("Received Package"))
        .update(values! { title: "Refunded" })
        .await?;

    Ok(())
}
