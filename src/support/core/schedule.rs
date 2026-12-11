//! Port of `CoreServiceProvider::registerExchangeRateSchedule`: when the `exchange-rate:update`
//! command runs, as the admin configured it.

use super::config::{display, is_truthy};

/// The cron expression `exchange-rate:update` is scheduled at by the
/// `general.exchange_rates.schedule.*` settings (`daily` at `00:00` unless set; `weekly` on
/// Mondays, `monthly` on the first), or `None` while the schedule is disabled.
pub async fn exchange_rate_update() -> laravel::Result<Option<String>> {
    let Ok(core) = super::load().await else {
        return Ok(None);
    };

    if !is_truthy(&core.config_data("general.exchange_rates.schedule.enabled")) {
        return Ok(None);
    }

    let frequency = setting_or(core.config_data("general.exchange_rates.schedule.frequency"), "daily");
    let time = setting_or(core.config_data("general.exchange_rates.schedule.time"), "00:00");

    let (hour, minute) = hour_and_minute(&time);

    Ok(Some(match frequency.as_str() {
        "weekly" => format!("{minute} {hour} * * 1"),
        "monthly" => format!("{minute} {hour} 1 * *"),
        _ => format!("{minute} {hour} * * *"),
    }))
}

/// `$value ?: $default`.
fn setting_or(value: serde_json::Value, default: &str) -> String {
    if is_truthy(&value) {
        display(&value)
    } else {
        default.to_owned()
    }
}

/// `Event::dailyAt($time)`'s reading of `HH:MM`: each segment as an integer.
fn hour_and_minute(time: &str) -> (u32, u32) {
    let mut segments = time
        .split(':')
        .map(|segment| segment.trim().parse::<u32>().unwrap_or(0));

    (segments.next().unwrap_or(0), segments.next().unwrap_or(0))
}
