//! Port of `Core/tests/Unit/ScheduleTest.php`.
//!
//! The Rust schedule is declared once at boot, so what Bagisto's freshly built `Schedule` holds
//! for `exchange-rate:update` is `schedule::exchange_rate_update`: the cron expression the stored
//! settings schedule it at, or `None` when they don't.

use app::support::core::{cache_generation, schedule};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::set_config;

/// Save the exchange rate schedule settings and read what a freshly built schedule holds for the
/// update command.
async fn scheduled_exchange_rate_update(settings: &[(&str, &str)]) -> laravel::Result<Option<String>> {
    for (field, value) in settings {
        set_config(&[(&format!("general.exchange_rates.schedule.{field}"), json!(value))]).await?;
    }

    cache_generation::bump("Webkul\\Core\\Repositories\\CoreConfigRepository").await?;

    schedule::exchange_rate_update().await
}

// ============================================================================
// Exchange Rate Update
// ============================================================================

#[laravel::test]
async fn should_not_schedule_the_exchange_rate_update_while_the_schedule_is_disabled(
    _app: Application,
) -> laravel::Result<()> {
    let event = scheduled_exchange_rate_update(&[("enabled", "0"), ("frequency", "daily"), ("time", "02:30")]).await?;

    assert_eq!(event, None);
    Ok(())
}

#[laravel::test]
async fn should_schedule_the_exchange_rate_update_daily_at_midnight_when_no_frequency_or_time_is_set(
    _app: Application,
) -> laravel::Result<()> {
    let event = scheduled_exchange_rate_update(&[("enabled", "1"), ("frequency", ""), ("time", "")]).await?;

    assert_eq!(event.as_deref(), Some("0 0 * * *"));
    Ok(())
}

async fn schedules_at_the_configured_frequency_and_time(frequency: &str, expression: &str) -> laravel::Result<()> {
    let event =
        scheduled_exchange_rate_update(&[("enabled", "1"), ("frequency", frequency), ("time", "02:30")]).await?;

    assert_eq!(event.as_deref(), Some(expression));
    Ok(())
}

#[laravel::test]
async fn should_schedule_the_exchange_rate_update_at_the_configured_frequency_and_time__dataset_daily(
    _app: Application,
) -> laravel::Result<()> {
    schedules_at_the_configured_frequency_and_time("daily", "30 2 * * *").await
}

#[laravel::test]
async fn should_schedule_the_exchange_rate_update_at_the_configured_frequency_and_time__dataset_weekly_on_monday(
    _app: Application,
) -> laravel::Result<()> {
    schedules_at_the_configured_frequency_and_time("weekly", "30 2 * * 1").await
}

#[laravel::test]
async fn should_schedule_the_exchange_rate_update_at_the_configured_frequency_and_time__dataset_monthly_on_the_first(
    _app: Application,
) -> laravel::Result<()> {
    schedules_at_the_configured_frequency_and_time("monthly", "30 2 1 * *").await
}
