// Ported from packages/Webkul/RMA/src/Database/Migrations/2026_06_24_000001_rename_neutral_rma_statuses.php
use laravel::db::{self, Transaction, col, values};

const RENAMES: [(i64, &str, &str); 6] = [
    (1, "Pending", "Pending Review"),
    (2, "Accept", "Approved"),
    (3, "Awaiting", "Awaiting Return"),
    (4, "Dispatched Package", "Return In Transit"),
    (7, "Declined", "Request Declined"),
    (9, "Canceled", "Request Canceled"),
];

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (id, old, new) in RENAMES {
        db::table("rma_statuses")
            .filter(col("id").eq(id))
            .filter(col("title").eq(old))
            .update(values! { title: new })
            .await?;
    }

    Ok(())
}
