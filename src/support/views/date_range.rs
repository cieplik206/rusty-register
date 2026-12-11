//! `Webkul\Admin\Enums\Components\DateRangeOptionEnum`: the preset ranges the admin date range
//! picker offers. The DataGrid has an enum of its own, `crate::data_grid::column::DateRangeOption`.

use laravel::time::civil::Date;
use laravel::time::{ToSpan, ZonedDateTime};
use minijinja::Value;
use serde_json::json;

use crate::support::php;
use crate::support::translator::trans;

/// `DateRangeOptionEnum::options($format)`: each preset's name, label and bounds, formatted with
/// PHP's `date()` characters.
pub fn date_range_options(format: Option<&str>) -> Value {
    let format = format.unwrap_or("Y-m-d H:i:s");
    let now = php::now();
    let today = start_of_day(&now);

    let presets = [
        ("today", "today", today.clone(), end_of_day(&now)),
        ("yesterday", "yesterday", add_days(&today, -1), sub_second(&today)),
        (
            "last_thirty_days",
            "last-thirty-days",
            start_of_day(&add_days(&now, -30)),
            end_of_day(&now),
        ),
        (
            "this_week",
            "this-week",
            start_of_week(&now),
            end_of_day(&add_days(&start_of_week(&now), 6)),
        ),
        ("this_month", "this-month", start_of_month(&now), end_of_month(&now)),
        (
            "last_month",
            "last-month",
            start_of_month(&sub_months(&now, 1)),
            end_of_month(&sub_months(&now, 1)),
        ),
        (
            "last_three_months",
            "last-three-months",
            start_of_month(&sub_months(&now, 3)),
            end_of_month(&sub_months(&now, 1)),
        ),
        (
            "last_six_months",
            "last-six-months",
            start_of_month(&sub_months(&now, 6)),
            end_of_month(&sub_months(&now, 1)),
        ),
        (
            "this_year",
            "this-year",
            on_date(&now, now.date().first_of_year()),
            end_of_year(&now),
        ),
    ];

    Value::from_serialize(
        presets
            .iter()
            .map(|(name, label, from, to)| {
                json!({
                    "name": name,
                    "label": trans(&format!("admin::app.components.date-range-picker.presets.{label}"), &[]),
                    "from": php::date(format, from),
                    "to": php::date(format, to),
                })
            })
            .collect::<Vec<_>>(),
    )
}

fn start_of_day(time: &ZonedDateTime) -> ZonedDateTime {
    time.start_of_day().unwrap_or_else(|_| time.clone())
}

/// Carbon's `endOfDay()`: the day's last microsecond.
fn end_of_day(time: &ZonedDateTime) -> ZonedDateTime {
    sub_microsecond(&add_days(&start_of_day(time), 1))
}

fn add_days(time: &ZonedDateTime, days: i64) -> ZonedDateTime {
    time.checked_add(days.days()).unwrap_or_else(|_| time.clone())
}

fn sub_second(time: &ZonedDateTime) -> ZonedDateTime {
    time.checked_sub(1.second()).unwrap_or_else(|_| time.clone())
}

fn sub_microsecond(time: &ZonedDateTime) -> ZonedDateTime {
    time.checked_sub(1.microsecond()).unwrap_or_else(|_| time.clone())
}

/// Carbon's `startOfWeek()`, weeks starting on Monday.
fn start_of_week(time: &ZonedDateTime) -> ZonedDateTime {
    start_of_day(&add_days(time, -i64::from(time.weekday().to_monday_zero_offset())))
}

/// Midnight of `date` in the time's zone.
fn on_date(time: &ZonedDateTime, date: Date) -> ZonedDateTime {
    date.in_tz(time.time_zone().iana_name().unwrap_or("UTC"))
        .unwrap_or_else(|_| time.clone())
}

fn start_of_month(time: &ZonedDateTime) -> ZonedDateTime {
    on_date(time, time.date().first_of_month())
}

fn end_of_month(time: &ZonedDateTime) -> ZonedDateTime {
    end_of_day(&on_date(time, time.date().last_of_month()))
}

fn end_of_year(time: &ZonedDateTime) -> ZonedDateTime {
    end_of_day(&on_date(time, time.date().last_of_year()))
}

/// Carbon's `subMonths($months)`, which overflows a day the target month lacks into the next
/// month (31 March less one month is 3 March).
fn sub_months(time: &ZonedDateTime, months: i32) -> ZonedDateTime {
    let date = time.date();
    let index = i32::from(date.year()) * 12 + i32::from(date.month()) - 1 - months;
    let (year, month) = (index.div_euclid(12), index.rem_euclid(12) + 1);

    let Ok(first) = Date::new(year as i16, month as i8, 1) else {
        return time.clone();
    };
    let Ok(day) = first.checked_add(i64::from(date.day() - 1).days()) else {
        return time.clone();
    };

    day.to_datetime(time.time())
        .in_tz(time.time_zone().iana_name().unwrap_or("UTC"))
        .unwrap_or_else(|_| time.clone())
}
