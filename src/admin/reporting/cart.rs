//! Port of `packages/Webkul/Admin/src/Helpers/Reporting/Cart.php`.

use std::ops::{Deref, DerefMut};

use laravel::db::{self, Builder, col};
use laravel::time::{Dates, ToSpan, ZonedDateTime};
use serde_json::{Map, Value};

pub use super::Progress;
use super::{Window, between, count, limited, rows, sum};

/// Port of `Webkul\Admin\Helpers\Reporting\Cart`: cart figures for the channels and dates of a
/// reporting window.
#[derive(Clone, Debug)]
pub struct CartReporting {
    pub window: Window,
}

impl Deref for CartReporting {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

impl DerefMut for CartReporting {
    fn deref_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl From<Window> for CartReporting {
    fn from(window: Window) -> Self {
        Self { window }
    }
}

impl CartReporting {
    /// `app(Cart::class)`: the helper for the request's `channel`, `start` and `end`.
    pub async fn new() -> laravel::Result<Self> {
        Ok(Window::new().await?.into())
    }

    /// `setChannel($code)`: narrows the figures to the channel with the code, or to every channel
    /// when `None`.
    pub async fn set_channel(mut self, code: Option<&str>) -> laravel::Result<Self> {
        self.window.set_channel(code).await?;

        Ok(self)
    }

    fn carts(&self) -> Builder {
        db::table("cart").filter(self.in_channels("channel_id"))
    }

    /// The active carts of the dates, up to two days before their end, as abandoned carts are.
    fn abandoned(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> Builder {
        self.carts()
            .filter(col("is_active").eq(true))
            .filter(between("created_at", start, &end.minus(2.days())))
    }

    /// `getTotalCartsProgress()`.
    pub async fn total_carts_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_carts(&self.last_start_date, &self.last_end_date).await?,
            self.total_carts(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTodayCartsProgress()`.
    pub async fn today_carts_progress(&self) -> laravel::Result<Progress<i64>> {
        let (yesterday_start, yesterday_end) = super::yesterday()?;
        let (today_start, today_end) = super::today()?;

        Ok(Progress::new(
            self.total_carts(&yesterday_start, &yesterday_end).await?,
            self.total_carts(&today_start, &today_end).await?,
        ))
    }

    /// `getTotalAbandonedSalesProgress()`.
    pub async fn total_abandoned_sales_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_abandoned_sales(&self.last_start_date, &self.last_end_date)
                .await?,
            self.total_abandoned_sales(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTotalAbandonedCartsProgress()`.
    pub async fn total_abandoned_carts_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_abandoned_carts(&self.last_start_date, &self.last_end_date)
                .await?,
            self.total_abandoned_carts(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTotalAbandonedCartRateProgress()`.
    pub async fn total_abandoned_cart_rate_progress(&self) -> laravel::Result<Progress<f64>> {
        Ok(Progress::new(
            self.total_abandoned_cart_rate(&self.last_start_date, &self.last_end_date)
                .await?,
            self.total_abandoned_cart_rate(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTotalCarts($startDate, $endDate)`.
    pub async fn total_carts(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(self.carts().filter(between("created_at", start, end))).await
    }

    /// `getTotalAbandonedCarts($startDate, $endDate)`.
    pub async fn total_abandoned_carts(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(self.abandoned(start, end)).await
    }

    /// `getTotalAbandonedCartRate($startDate, $endDate)`: the share, in percent, of the carts
    /// created between the dates that were abandoned.
    pub async fn total_abandoned_cart_rate(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<f64> {
        let total_carts = self.total_carts(start, end).await?;
        if total_carts == 0 {
            return Ok(0.0);
        }

        Ok((self.total_abandoned_carts(start, end).await? * 100) as f64 / total_carts as f64)
    }

    /// `getTotalAbandonedSales($startDate, $endDate)`, an `int` in PHP.
    pub async fn total_abandoned_sales(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        Ok(sum(self.abandoned(start, end), "base_grand_total").await? as i64)
    }

    fn abandoned_items(&self) -> Builder {
        db::table("cart_items")
            .left_join("cart", col("cart_items.cart_id").eq(col("cart.id")))
            .filter(col("is_active").eq(true))
            .filter(self.in_channels("cart.channel_id"))
            .filter(between(
                "cart.created_at",
                &self.start_date,
                &self.end_date.minus(2.days()),
            ))
    }

    /// `getAbandonedCartProducts($limit)`.
    pub async fn abandoned_cart_products(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .abandoned_items()
            .select([
                col("product_id").alias("id"),
                col("name").alias("name"),
                db::raw!("COUNT(*)").alias("count"),
            ])
            .group_by(["product_id", "name"])
            .order_by(col("count").desc());

        rows(limited(query, limit)).await
    }

    /// `getTotalAbandonedCartProducts()`: `distinct('product_id')->count()`, which Laravel counts
    /// as `COUNT(DISTINCT product_id)`.
    pub async fn total_abandoned_cart_products(&self) -> laravel::Result<i64> {
        Ok(super::aggregate(self.abandoned_items(), "COUNT(DISTINCT product_id)")
            .await?
            .unwrap_or_default() as i64)
    }

    /// `getTotalUniqueCartsUsers($startDate, $endDate)`.
    pub async fn total_unique_carts_users(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        let users = rows(
            self.carts()
                .select(["customer_email", "customer_id"])
                .filter(between("created_at", start, end))
                .group_by(["customer_email", "customer_id"]),
        )
        .await?;

        Ok(users.len() as i64)
    }
}
