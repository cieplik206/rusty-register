//! `RMAStatusSeeder`: the default return statuses and their colors.

use laravel::db::{self, values};

use crate::seeders::installer::sync_sequences;

const STATUSES: [(i32, &str, &str); 9] = [
    (1, "Pending Review", "#efb308"),
    (2, "Approved", "#12af56"),
    (3, "Awaiting Return", "#f59e0b"),
    (4, "Return In Transit", "#3b82f6"),
    (5, "Refunded", "#10b981"),
    (6, "Solved", "#47b84f"),
    (7, "Request Declined", "#e11d48"),
    (8, "Item Canceled", "#dc2626"),
    (9, "Request Canceled", "#991b1b"),
];

pub async fn seed() -> laravel::Result<()> {
    db::table("rma_statuses").delete().await?;

    let statuses: Vec<_> = STATUSES
        .iter()
        .map(|&(id, title, color)| {
            values! {
                id: id,
                title: title,
                status: true,
                color: color,
                "default": 1,
            }
        })
        .collect();

    db::table("rma_statuses").insert(statuses).await?;

    sync_sequences(&["rma_statuses"]).await
}
