//! Port of `packages/Webkul/Omnibus/src/Console/Commands`: capturing and purging the price
//! snapshots.

use laravel::console::{Console, command};
use laravel::db::{self, col};
use laravel::stream::TryStreamExt;

use super::{ENABLED_FIELD, OmnibusPriceManager};
use crate::models::product::Product;
use crate::support::core::{self, config};
use crate::support::translator::trans;

/// The page size of `SnapshotPrices`' `chunk(500)` over the products.
const CHUNK_SIZE: u64 = 500;

/// Capture Omnibus price snapshots for every active product across configured channels and
/// currencies.
#[command("omnibus:snapshot-prices")]
pub async fn snapshot_prices(console: &mut Console) -> laravel::Result<()> {
    let core = core::load().await?;

    let has_enabled_channel = core
        .all_channels()
        .iter()
        .any(|channel| config::is_truthy(&core.config_data_in(ENABLED_FIELD, Some(&channel.code), None)));

    if !has_enabled_channel {
        console.warn(trans("omnibus::app.console.disabled-all-channels", &[]));

        return Ok(());
    }

    // `whereHas('attribute_values', ...)` on the `status` attribute's boolean value.
    let active_product_ids = || {
        db::table("product_attribute_values")
            .join(
                "attributes",
                col("product_attribute_values.attribute_id").eq(col("attributes.id")),
            )
            .filter(col("attributes.code").eq("status"))
            .filter(col("product_attribute_values.boolean_value").eq(true))
            .select(["product_attribute_values.product_id"])
    };

    let total = Product::query()
        .filter(Product::id.is_in(active_product_ids()))
        .count()
        .await?;

    let manager = OmnibusPriceManager;
    let mut snapshot_count = 0;

    let mut progress = console.progress(total, "")?;

    let mut pages = Product::query()
        .filter(Product::id.is_in(active_product_ids()))
        .chunk_by_id(CHUNK_SIZE);

    while let Some(products) = pages.try_next().await? {
        snapshot_count += manager
            .record_bulk_price(&products, None, Some(&mut || progress.advance(1)))
            .await?;
    }

    progress.finish("")?;

    console.success(trans(
        "omnibus::app.console.snapshots-captured",
        &[("count", &snapshot_count.to_string())],
    ));

    Ok(())
}

/// Delete Omnibus price snapshots older than the configured retention window, or every snapshot
/// when --all is passed.
#[command("omnibus:purge-old-snapshots")]
pub async fn purge_old_snapshots(
    /// Delete every snapshot regardless of age
    #[arg(long)]
    all: bool,
    /// Skip the confirmation prompt when using --all
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let manager = OmnibusPriceManager;

    if all {
        if !force
            && !console
                .confirm(trans("omnibus::app.console.confirm-delete-all", &[]))
                .default(false)
                .await?
        {
            console.warn(trans("omnibus::app.console.aborted", &[]));

            return Ok(());
        }

        manager.clean_all_records().await?;

        console.success(trans("omnibus::app.console.all-deleted", &[]));

        return Ok(());
    }

    manager.clean_old_records().await?;

    console.success(trans("omnibus::app.console.old-purged", &[]));

    Ok(())
}
