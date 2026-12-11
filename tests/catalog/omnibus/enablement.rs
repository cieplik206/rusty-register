//! Port of `packages/Webkul/Omnibus/tests/Feature/EnablementTest.php`.

use app::models::omnibus::OmnibusPrice;
use app::omnibus::OmnibusPriceManager;
use app::support::core::{self, config};
use laravel::db;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::set_omnibus_enabled;

/// `beforeEach`: the manager, with no `is_enabled` row, no cached settings and no snapshot.
async fn set_up() -> laravel::Result<OmnibusPriceManager> {
    db::table("core_config")
        .filter(db::col("code").eq("catalog.products.omnibus.is_enabled"))
        .delete()
        .await?;

    core::refresh().await?;

    OmnibusPrice::query().delete().await?;

    Ok(OmnibusPriceManager)
}

/// `(int) $value`: PHP's integer cast of a scalar configuration value.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_f64().map_or(0, |number| number as i64),
        Value::String(text) => text.trim().parse::<f64>().map_or(0, |number| number as i64),
        other => i64::from(config::is_truthy(other)),
    }
}

// Wiring

#[laravel::test]
async fn should_wire_the_admin_field_default_to_the_omnibus_enabled_config_key(
    _app: Application,
) -> laravel::Result<()> {
    let _manager = set_up().await?;

    let field = config::field("catalog.products.omnibus.is_enabled");

    let field = field.expect("the field is declared");
    let configured = config::get("omnibus.enabled").cloned().unwrap_or(Value::Null);
    assert_eq!(field["default"], json!(php_int(&configured)));

    Ok(())
}

// Resolution Order

#[laravel::test]
async fn should_fall_back_to_the_admin_field_default_when_no_core_config_row_exists(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;

    let field_default = config::field("catalog.products.omnibus.is_enabled")
        .map(|field| config::is_truthy(&field["default"]))
        .unwrap_or(false);

    assert_eq!(manager.is_enabled().await?, field_default);

    Ok(())
}

#[laravel::test]
async fn should_prioritize_the_core_config_db_row_over_the_field_default(_app: Application) -> laravel::Result<()> {
    let manager = set_up().await?;

    set_omnibus_enabled(true).await?;

    assert!(manager.is_enabled().await?);

    Ok(())
}

#[laravel::test]
async fn should_respect_an_explicit_db_row_that_disables_omnibus_even_when_the_field_default_would_enable_it(
    _app: Application,
) -> laravel::Result<()> {
    let manager = set_up().await?;

    set_omnibus_enabled(false).await?;

    assert!(!manager.is_enabled().await?);

    Ok(())
}
