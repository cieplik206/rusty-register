//! `RMAReasonSeeder`: the default return reasons, each resolvable by a return or a cancellation.

use laravel::db::{self, values};

const REASONS: [&str; 5] = [
    "Manufacturer Defect",
    "Damaged During Shipping",
    "Wrong Description Online",
    "Dead On Arrival",
    "Product Not Received Yet",
];

const RESOLUTION_TYPES: [&str; 2] = ["return", "cancel_items"];

pub async fn seed() -> laravel::Result<()> {
    db::table("rma_reasons").delete().await?;
    db::table("rma_reason_resolutions").delete().await?;

    let now = laravel::now();

    let reasons: Vec<_> = REASONS
        .iter()
        .zip(1..)
        .map(|(&title, position)| {
            values! {
                title: title,
                status: true,
                position: position,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("rma_reasons").insert(reasons).await?;

    let reason_ids: Vec<i64> = db::table("rma_reasons").order_by("id").pluck("id").await?;

    let now = &now;
    let resolutions: Vec<_> = reason_ids
        .iter()
        .flat_map(|&reason_id| {
            RESOLUTION_TYPES.iter().map(move |&resolution_type| {
                values! {
                    rma_reason_id: reason_id,
                    resolution_type: resolution_type,
                    created_at: now,
                    updated_at: now,
                }
            })
        })
        .collect();

    db::table("rma_reason_resolutions").insert(resolutions).await?;

    Ok(())
}
