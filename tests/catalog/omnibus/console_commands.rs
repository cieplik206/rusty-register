//! Port of `packages/Webkul/Omnibus/tests/Feature/ConsoleCommandsTest.php`.

use app::models::omnibus::OmnibusPrice;
use app::support::translator::trans;
use laravel::testing::TestCommandResult;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::json;

use super::{create_snapshot, set_omnibus_enabled};
use crate::support::product::{create_simple_product, decimal};

/// `beforeEach`: Omnibus disabled and no snapshot left.
async fn set_up() -> laravel::Result<()> {
    set_omnibus_enabled(false).await?;

    OmnibusPrice::query().delete().await?;

    Ok(())
}

/// `Artisan::output()`: everything the command printed.
fn artisan_output(result: &TestCommandResult) -> String {
    format!("{}{}", result.output(), result.error_output())
}

// Snapshot Prices Command

#[laravel::test]
async fn should_capture_snapshots_when_omnibus_is_enabled(app: Application) -> laravel::Result<()> {
    set_up().await?;

    create_simple_product(json!({})).await?;

    set_omnibus_enabled(true).await?;

    let result = app.command("omnibus:snapshot-prices").await;

    assert!(
        artisan_output(&result).contains("Captured"),
        "{}",
        artisan_output(&result)
    );
    assert!(OmnibusPrice::query().count().await? > 0);

    Ok(())
}

#[laravel::test]
async fn should_warn_and_exit_when_omnibus_is_disabled_on_every_configured_channel(
    app: Application,
) -> laravel::Result<()> {
    set_up().await?;

    create_simple_product(json!({})).await?;

    let result = app.command("omnibus:snapshot-prices").await;

    let expected = trans("omnibus::app.console.disabled-all-channels", &[]);
    assert!(
        artisan_output(&result).contains(&expected),
        "{}",
        artisan_output(&result)
    );
    assert_eq!(OmnibusPrice::query().count().await?, 0);

    Ok(())
}

// Purge Old Snapshots Command

#[laravel::test]
async fn should_purge_snapshots_older_than_the_retention_window_and_keep_recent_ones(
    app: Application,
) -> laravel::Result<()> {
    set_up().await?;

    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 50.00, laravel::now().minus(40.days()).timestamp()).await?;

    create_snapshot(product.id, 100.00, laravel::now().minus(5.days()).timestamp()).await?;

    let result = app.command("omnibus:purge-old-snapshots").await;

    assert_eq!(OmnibusPrice::query().count().await?, 1);
    assert_eq!(
        OmnibusPrice::query()
            .first()
            .await?
            .expect("one snapshot is left")
            .price,
        decimal(100.00)
    );
    let expected = trans("omnibus::app.console.old-purged", &[]);
    assert!(
        artisan_output(&result).contains(&expected),
        "{}",
        artisan_output(&result)
    );

    Ok(())
}

// Purge Every Snapshot Command

#[laravel::test]
async fn should_delete_every_snapshot_when_all_and_force_are_passed(app: Application) -> laravel::Result<()> {
    set_up().await?;

    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 100.00, laravel::now().minus(5.days()).timestamp()).await?;

    create_snapshot(product.id, 50.00, laravel::now().minus(1.days()).timestamp()).await?;

    let result = app.command("omnibus:purge-old-snapshots --all --force").await;

    assert_eq!(OmnibusPrice::query().count().await?, 0);
    let expected = trans("omnibus::app.console.all-deleted", &[]);
    assert!(
        artisan_output(&result).contains(&expected),
        "{}",
        artisan_output(&result)
    );

    Ok(())
}

#[laravel::test]
async fn should_abort_all_without_force_when_running_non_interactively(app: Application) -> laravel::Result<()> {
    set_up().await?;

    let product = create_simple_product(json!({})).await?;

    create_snapshot(product.id, 100.00, laravel::now().minus(1.days()).timestamp()).await?;

    let result = app.command("omnibus:purge-old-snapshots --all --no-interaction").await;

    assert_eq!(OmnibusPrice::query().count().await?, 1);
    let expected = trans("omnibus::app.console.aborted", &[]);
    assert!(
        artisan_output(&result).contains(&expected),
        "{}",
        artisan_output(&result)
    );

    Ok(())
}
