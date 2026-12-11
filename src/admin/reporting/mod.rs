//! Port of `packages/Webkul/Admin/src/Helpers/Reporting`: the figures behind the admin dashboard
//! and reports. [`Window`] is `AbstractReporting`, the channels and dates every helper reads.

pub mod cart;
pub mod customer;
pub mod dashboard;
pub mod facade;
pub mod product;
pub mod sale;

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Condition, col};
use laravel::time::{Dates, ToSpan, Unit, ZonedDateTime};
use serde_json::{Map, Value, json};

use crate::data_grid::GridRow;
use crate::models::core::Channel;
use crate::support::core::grammar::{date_format, extract_date_part};
pub use crate::support::php::php_float;
use crate::support::{core, php};

/// A figure for the reporting window and the window before it, with the change between them,
/// as the reporting helpers return it (`['previous' => .., 'current' => .., 'progress' => ..]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Progress<T> {
    pub previous: T,
    pub current: T,
    pub progress: f64,
}

/// A figure PHP tests for truthiness, as `getPercentageChange` does, and encodes as it types it.
pub trait Figure: Copy {
    fn as_f64(self) -> f64;

    fn to_json(self) -> Value;
}

impl Figure for i64 {
    fn as_f64(self) -> f64 {
        self as f64
    }

    fn to_json(self) -> Value {
        json!(self)
    }
}

impl Figure for f64 {
    fn as_f64(self) -> f64 {
        self
    }

    fn to_json(self) -> Value {
        php_float(self)
    }
}

/// `?float`, as `getAverageSales` returns `null` for a window without orders.
impl Figure for Option<f64> {
    fn as_f64(self) -> f64 {
        self.unwrap_or_default()
    }

    fn to_json(self) -> Value {
        self.map_or(Value::Null, php_float)
    }
}

impl<T: Figure> Progress<T> {
    /// `['previous' => $previous, 'current' => $current, 'progress' => getPercentageChange(..)]`.
    pub fn new(previous: T, current: T) -> Self {
        Self {
            previous,
            current,
            progress: percentage_change(previous.as_f64(), current.as_f64())
                .as_f64()
                .unwrap_or_default(),
        }
    }

    /// The array PHP encodes.
    pub fn to_json(&self) -> Value {
        json!({
            "previous": self.previous.to_json(),
            "current": self.current.to_json(),
            "progress": percentage_change(self.previous.as_f64(), self.current.as_f64()),
        })
    }

    /// The array of a money figure, with its current value formatted in the base currency.
    pub fn to_money_json(&self) -> Value {
        json!({
            "previous": self.previous.to_json(),
            "current": self.current.to_json(),
            "formatted_total": format_base_price(self.current.as_f64()),
            "progress": percentage_change(self.previous.as_f64(), self.current.as_f64()),
        })
    }
}

/// `AbstractReporting::getPercentageChange($previous, $current)`: `100` or `0` when there was
/// nothing before, else the change in percent as a float.
pub fn percentage_change(previous: f64, current: f64) -> Value {
    if previous == 0.0 {
        return json!(if current != 0.0 { 100 } else { 0 });
    }

    json!((current - previous) / previous * 100.0)
}

/// `$part * 100 / $whole`, or `0` when there is no whole, as the facade works out each row's share.
pub fn share(part: f64, whole: f64) -> Value {
    if whole == 0.0 {
        return json!(0);
    }

    php_float(part * 100.0 / whole)
}

/// `core()->formatBasePrice($price)`.
pub fn format_base_price(price: f64) -> String {
    match core::try_current() {
        Some(core) => core.format_base_price(Some(price)),
        None => price.to_string(),
    }
}

/// `request()->query($key)`.
pub fn query(key: &str) -> Option<String> {
    core::try_current().and_then(|core| core.query(key))
}

/// `request()->query('period') ?? 'day'`, the period of a report's table.
pub fn table_period() -> String {
    query("period").unwrap_or_else(|| "day".to_owned())
}

/// Port of `Webkul\Admin\Helpers\Reporting\AbstractReporting`: the channels and dates of a
/// reporting window and of the window before it.
#[derive(Clone, Debug)]
pub struct Window {
    pub channel_ids: Vec<u32>,
    pub start_date: ZonedDateTime,
    pub end_date: ZonedDateTime,
    pub last_start_date: ZonedDateTime,
    pub last_end_date: ZonedDateTime,
}

impl Window {
    /// `AbstractReporting::__construct()`: the request's `channel`, `start` and `end`, every channel
    /// and the last 30 days up to now when the request names none.
    pub async fn new() -> laravel::Result<Self> {
        let channel = query("channel");
        let start = core::try_current()
            .and_then(|core| core.input("start"))
            .and_then(|start| php::parse_date(&start));
        let end = core::try_current()
            .and_then(|core| core.input("end"))
            .and_then(|end| php::parse_date(&end));

        let now = php::now();
        let mut window = Self {
            channel_ids: Vec::new(),
            start_date: now.clone(),
            end_date: now.clone(),
            last_start_date: now.clone(),
            last_end_date: now,
        };

        window.set_channel(channel.as_deref()).await?;
        window.set_dates(start, end)?;

        Ok(window)
    }

    /// `setChannel($code)`: the channel with the code, or every channel.
    pub async fn set_channel(&mut self, code: Option<&str>) -> laravel::Result<()> {
        let channels = match core::try_current() {
            Some(core) => core.all_channels().to_vec(),
            None => Channel::query().order_by(Channel::id).get().await?,
        };

        self.channel_ids = channels
            .iter()
            .filter(|channel| code.is_none_or(|code| channel.code == code))
            .map(|channel| channel.id)
            .collect();

        Ok(())
    }

    /// `setStartDate($start)` and `setEndDate($end)`, with the previous window as long as this one
    /// and ending where it starts.
    fn set_dates(&mut self, start: Option<ZonedDateTime>, end: Option<ZonedDateTime>) -> laravel::Result<()> {
        let now = php::now();

        self.start_date = match start {
            Some(start) => start.start_of_day()?,
            None => now.minus(30.days()).start_of_day()?,
        };

        self.end_date = match end {
            Some(end) if end.end_of_day()? <= now => end.end_of_day()?,
            _ => now,
        };

        let days = self.start_date.diff_in_days(&self.end_date).abs();
        self.last_start_date = self.start_date.minus(days.days());
        self.last_end_date = self.start_date.clone();

        Ok(())
    }

    /// `getStartDate()`.
    pub fn start_date(&self) -> &ZonedDateTime {
        &self.start_date
    }

    /// `getEndDate()`.
    pub fn end_date(&self) -> &ZonedDateTime {
        &self.end_date
    }

    /// `getLastStartDate()`.
    pub fn last_start_date(&self) -> &ZonedDateTime {
        &self.last_start_date
    }

    /// `getLastEndDate()`.
    pub fn last_end_date(&self) -> &ZonedDateTime {
        &self.last_end_date
    }

    /// `whereIn($column, $this->channelIds)`.
    pub fn in_channels(&self, column: &str) -> Condition {
        col(column).is_in(&self.channel_ids)
    }

    /// `getTimeInterval($startDate, $endDate, $period)`: the SQL expression grouping rows by
    /// interval, over a `created_at` column, and the intervals of the dates.
    pub fn time_interval(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        period: &str,
    ) -> laravel::Result<TimeInterval> {
        let created_at = local_time("created_at");

        if period == "auto" {
            let intervals = months_interval(start, end)?;
            if !intervals.is_empty() {
                return Ok(TimeInterval {
                    group_column: extract_date_part("MONTH", &created_at),
                    intervals,
                });
            }

            let intervals = weeks_interval(start, end)?;
            if !intervals.is_empty() {
                return Ok(TimeInterval {
                    group_column: extract_date_part("WEEK", &created_at),
                    intervals,
                });
            }

            return Ok(TimeInterval {
                group_column: extract_date_part("DAYOFYEAR", &created_at),
                intervals: days_interval(start, end)?,
            });
        }

        let (sql_format, php_format) = match period {
            "year" => ("%Y", "Y"),
            "month" => ("%Y-%m", "Y-m"),
            _ => ("%Y-%m-%d", "Y-m-d"),
        };
        let step = match period {
            "year" => 1.year(),
            "month" => 1.month(),
            "week" => 1.week(),
            _ => 1.day(),
        };

        let mut intervals = Vec::new();
        let mut index = 0;
        loop {
            let date = self.start_date.plus(step * index);
            if date > self.end_date {
                break;
            }

            let formatted = php::date(php_format, &date);
            intervals.push(Interval {
                filter: json!(formatted),
                start: formatted,
            });
            index += 1;
        }

        Ok(TimeInterval {
            group_column: date_format(&created_at, sql_format),
            intervals,
        })
    }

    /// `getOverTimeStats` and its kin: the value expression over the query's rows in each interval
    /// of the dates, with how many rows each holds when `with_count`.
    #[allow(clippy::too_many_arguments)]
    pub async fn over_time(
        &self,
        query: Builder,
        date_column: &str,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        value: &str,
        period: &str,
        with_count: bool,
    ) -> laravel::Result<Vec<Value>> {
        let config = self.time_interval(start, end, period)?;
        let group_column = config.group_column.replace("created_at", date_column);

        let mut query = query.select([
            db::raw!(AssertSqlSafe(group_column)).alias("date"),
            db::raw!(AssertSqlSafe(value.to_owned())).alias("total"),
        ]);
        if with_count {
            query = query.add_select([db::raw!("COUNT(*)").alias("count")]);
        }

        let results = rows(query.filter(between(date_column, start, end)).group_by(["date"])).await?;

        Ok(config
            .intervals
            .iter()
            .map(|interval| {
                let row = results
                    .iter()
                    .find(|row| loosely_equal(row.get("date").unwrap_or(&Value::Null), &interval.filter));

                let mut stat = Map::new();
                stat.insert("label".to_owned(), json!(interval.start));
                stat.insert(
                    "total".to_owned(),
                    row.and_then(|row| row.get("total").filter(|total| !total.is_null()).cloned())
                        .unwrap_or(json!(0)),
                );
                if with_count {
                    stat.insert(
                        "count".to_owned(),
                        row.and_then(|row| row.get("count").cloned()).unwrap_or(json!(0)),
                    );
                }

                Value::Object(stat)
            })
            .collect())
    }
}

/// An interval of a report: the group value its rows carry, and its label.
#[derive(Clone, Debug)]
pub struct Interval {
    pub filter: Value,
    pub start: String,
}

/// `getTimeInterval()`'s `['group_column' => .., 'intervals' => ..]`.
#[derive(Clone, Debug)]
pub struct TimeInterval {
    pub group_column: String,
    pub intervals: Vec<Interval>,
}

/// `whereBetween($column, [$start, $end])`.
pub fn between(column: &str, start: &ZonedDateTime, end: &ZonedDateTime) -> Condition {
    col(column).between(start.timestamp(), end.timestamp())
}

/// `translatedFormat('d M')`.
fn day_month(date: &ZonedDateTime) -> String {
    php::date("d M", date)
}

/// `getMonthsInterval($startDate, $endDate)`: one interval a month, when the dates span more
/// than five months.
fn months_interval(start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<Vec<Interval>> {
    let total_months = whole_months_between(start, end)? + 1;
    if total_months <= 5 {
        return Ok(Vec::new());
    }

    let mut intervals = Vec::new();
    for index in 0..total_months {
        let interval_start = start.plus(index.months()).start_of_day()?;

        intervals.push(Interval {
            filter: json!(interval_start.month()),
            start: day_month(&interval_start),
        });
    }

    Ok(intervals)
}

/// `getWeeksInterval($startDate, $endDate)`: one interval a week, when the dates span more than
/// six weeks.
fn weeks_interval(start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<Vec<Interval>> {
    let start_week_day = week_range(start, false).start_of_day()?.plus(1.second());
    let end_week_day = week_range(end, true).end_of_day()?;

    let total_weeks = start_week_day.diff_in_days(&end_week_day).abs() / 7;
    if total_weeks <= 6 {
        return Ok(Vec::new());
    }

    let mut intervals = Vec::new();
    for index in 0..total_weeks {
        let week_start = if index == 0 {
            start.clone()
        } else {
            week_range(&start.plus(index.weeks()), false)
                .start_of_day()?
                .plus(1.second())
        };

        intervals.push(Interval {
            filter: json!(week_of_year(&week_start)),
            start: day_month(&week_start),
        });
    }

    Ok(intervals)
}

/// `getDaysInterval($startDate, $endDate)`: one interval a day.
fn days_interval(start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<Vec<Interval>> {
    let total_days = start.diff_in_days(end).abs() + 1;

    let mut intervals = Vec::new();
    for index in 0..total_days {
        let day = start.plus(index.days());

        intervals.push(Interval {
            filter: json!(day.day_of_year()),
            start: day_month(&day.start_of_day()?),
        });
    }

    Ok(intervals)
}

/// `(int) abs($start->diffInMonths($end))`: whole months between the dates.
fn whole_months_between(start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
    let span = start.until((Unit::Month, end))?;

    Ok(i64::from(span.get_months()).abs())
}

/// `core()->xWeekRange($date, $day)`: the Sunday the date's week starts on, or the Saturday it
/// ends on.
fn week_range(date: &ZonedDateTime, end: bool) -> ZonedDateTime {
    let weekday = i64::from(date.weekday().to_sunday_zero_offset());

    if end {
        date.plus((6 - weekday).days())
    } else {
        date.minus(weekday.days())
    }
}

/// Carbon's `week` in the `en` locale: weeks start on Sunday and the week holding January 1st is
/// the first.
fn week_of_year(date: &ZonedDateTime) -> i64 {
    let first_weekday = date
        .first_of_year()
        .map(|first| i64::from(first.weekday().to_sunday_zero_offset()))
        .unwrap_or_default();

    (i64::from(date.day_of_year()) - 1 + first_weekday) / 7 + 1
}

/// The loose `==` Laravel's `Collection::where` compares a grouped value with a filter by.
fn loosely_equal(value: &Value, filter: &Value) -> bool {
    let text = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.as_f64().map(php::float_to_string).unwrap_or_default(),
        other => other.to_string(),
    };

    text(value) == text(filter)
}

/// The column in the application's timezone. Bagisto stores local times, this port stores UTC,
/// so the column is shifted before its date parts are read.
pub fn local_time(column: &str) -> String {
    let timezone = php::timezone();

    format!("({column} AT TIME ZONE 'UTC' AT TIME ZONE '{timezone}')")
}

/// `$query->sum(DB::raw($expression))` and its kin: the single aggregate the query selects.
pub async fn aggregate(query: Builder, expression: &str) -> laravel::Result<Option<f64>> {
    let row = query
        .select([db::raw!(AssertSqlSafe(expression.to_owned())).alias("aggregate")])
        .first::<GridRow>()
        .await?;

    Ok(row
        .and_then(|GridRow(row)| row.get("aggregate").cloned())
        .filter(|value| !value.is_null())
        .map(|value| number(&value)))
}

/// `$query->sum(..)`, which is `0` when no row matches.
pub async fn sum(query: Builder, expression: &str) -> laravel::Result<f64> {
    Ok(aggregate(query, &format!("SUM({expression})"))
        .await?
        .unwrap_or_default())
}

/// `$query->count()`.
pub async fn count(query: Builder) -> laravel::Result<i64> {
    Ok(i64::try_from(query.count().await?).unwrap_or(i64::MAX))
}

/// A number read from a row, as PHP casts numeric text.
pub fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => 0.0,
    }
}

/// The rows of a query, as PHP models carry their selected columns.
pub async fn rows(query: Builder) -> laravel::Result<Vec<Map<String, Value>>> {
    Ok(query
        .get::<GridRow>()
        .await?
        .into_iter()
        .map(|GridRow(row)| row)
        .collect())
}

/// `->limit($limit)`, which a `null` limit leaves off.
pub fn limited(query: Builder, limit: Option<u64>) -> Builder {
    match limit {
        Some(limit) => query.limit(limit),
        None => query,
    }
}

/// `now()->today()` to `now()->endOfDay()`.
pub fn today() -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    let now = php::now();

    Ok((now.start_of_day()?, now.end_of_day()?))
}

/// `now()->subDay()->startOfDay()` to `now()->subDay()->endOfDay()`.
pub fn yesterday() -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    let yesterday = php::now().minus(1.day());

    Ok((yesterday.start_of_day()?, yesterday.end_of_day()?))
}

/// A table report: `['columns' => [['key' => .., 'label' => ..], ..], 'records' => ..]`.
pub fn table(prefix: &str, columns: &[(&str, &str)], records: Value) -> Value {
    let columns: Vec<Value> = columns
        .iter()
        .map(|(key, label)| {
            json!({
                "key": key,
                "label": crate::support::translator::trans(&format!("{prefix}.{label}"), &[]),
            })
        })
        .collect();

    json!({ "columns": columns, "records": records })
}

/// `$record['formatted_total'] = core()->formatBasePrice($record['total'])` over each record.
pub fn with_formatted_total(records: Vec<Value>) -> Value {
    Value::Array(
        records
            .into_iter()
            .map(|mut record| {
                let total = number(&record["total"]);
                record["formatted_total"] = json!(format_base_price(total));
                record
            })
            .collect(),
    )
}

/// The product's images as `$product->images` serializes them, ordered by position.
pub async fn product_images(product_id: u32) -> laravel::Result<Vec<Value>> {
    use crate::models::product::ProductImage;

    let images = ProductImage::query()
        .filter(ProductImage::product_id.eq(product_id))
        .order_by(ProductImage::position)
        .get()
        .await?;

    Ok(images
        .into_iter()
        .map(|image| {
            let file_name = image.file_name();

            json!({
                "id": image.id,
                "type": image.r#type,
                "path": image.path,
                "product_id": image.product_id,
                "position": image.position,
                "url": crate::support::storage::url(&image.path),
                "file_name": file_name,
            })
        })
        .collect())
}

/// `$product->base_image_url`: the url of the product's first image.
pub fn base_image_url(images: &[Value]) -> Value {
    images.first().map(|image| image["url"].clone()).unwrap_or(Value::Null)
}
