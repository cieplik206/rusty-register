//! Port of `packages/Webkul/Admin/src/Helpers/Reporting/Customer.php`.

use std::ops::Deref;

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use laravel::time::ZonedDateTime;
use serde_json::{Map, Value};

use super::{Progress, Window, between, count, limited, rows};
use crate::support::core::grammar::concat;

/// Port of `Webkul\Admin\Helpers\Reporting\Customer`: customer figures for a reporting window.
#[derive(Clone, Debug)]
pub struct CustomerReporting {
    pub window: Window,
}

impl Deref for CustomerReporting {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

impl CustomerReporting {
    pub fn new(window: Window) -> Self {
        Self { window }
    }

    fn customers(&self) -> Builder {
        db::table("customers").filter(self.in_channels("channel_id"))
    }

    fn approved_reviews(&self) -> Builder {
        db::table("product_reviews")
            .left_join(
                "product_channels",
                col("product_reviews.product_id").eq(col("product_channels.product_id")),
            )
            .filter(col("status").eq("approved"))
    }

    /// `getTotalCustomersProgress()`.
    pub async fn total_customers_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_customers(&self.last_start_date, &self.last_end_date).await?,
            self.total_customers(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getPreviousTotalCustomersOverTime()`.
    pub async fn previous_total_customers_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.total_customers_over_time(&self.last_start_date, &self.last_end_date, "auto")
            .await
    }

    /// `getCurrentTotalCustomersOverTime($period)`.
    pub async fn current_total_customers_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.total_customers_over_time(&self.start_date, &self.end_date, period)
            .await
    }

    /// `getTodayCustomersProgress()`.
    pub async fn today_customers_progress(&self) -> laravel::Result<Progress<i64>> {
        let (yesterday_start, yesterday_end) = super::yesterday()?;
        let (today_start, today_end) = super::today()?;

        Ok(Progress::new(
            self.total_customers(&yesterday_start, &yesterday_end).await?,
            self.total_customers(&today_start, &today_end).await?,
        ))
    }

    /// `getTotalCustomers($startDate, $endDate)`.
    pub async fn total_customers(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(self.customers().filter(between("created_at", start, end))).await
    }

    /// `getTotalReviewsProgress()`.
    pub async fn total_reviews_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_reviews(&self.last_start_date, &self.last_end_date).await?,
            self.total_reviews(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getTotalReviews($startDate, $endDate)`.
    pub async fn total_reviews(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(
            self.approved_reviews()
                .filter(self.in_channels("channel_id"))
                .filter(between("created_at", start, end)),
        )
        .await
    }

    /// The orders of the window grouped by customer, with their names.
    fn orders_by_customer(&self) -> Builder {
        let full_name = concat(&["orders.customer_first_name", "' '", "orders.customer_last_name"]);

        db::table("orders")
            .select([
                col("orders.customer_id").alias("id"),
                col("orders.customer_email").alias("email"),
                db::raw!(AssertSqlSafe(full_name)).alias("full_name"),
            ])
            .filter(self.in_channels("channel_id"))
            .filter(between("created_at", &self.start_date, &self.end_date))
            .group_by([
                "orders.customer_email",
                "orders.customer_id",
                "orders.customer_first_name",
                "orders.customer_last_name",
            ])
    }

    /// `getCustomersWithMostSales($limit)`.
    pub async fn customers_with_most_sales(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .orders_by_customer()
            .add_select([
                db::raw!("SUM(base_grand_total_invoiced - base_grand_total_refunded)").alias("total"),
                db::raw!("COUNT(*)").alias("orders"),
            ])
            .order_by(col("total").desc());

        rows(limited(query, limit)).await
    }

    /// `getCustomersWithMostOrders($limit)`.
    pub async fn customers_with_most_orders(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .orders_by_customer()
            .add_select([db::raw!("COUNT(*)").alias("orders")])
            .order_by(col("orders").desc());

        rows(limited(query, limit)).await
    }

    /// `getCustomersWithMostReviews($limit)`.
    pub async fn customers_with_most_reviews(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let full_name = concat(&["customers.first_name", "' '", "customers.last_name"]);

        let query = db::table("product_reviews")
            .left_join("customers", col("product_reviews.customer_id").eq(col("customers.id")))
            .left_join(
                "product_channels",
                col("product_reviews.product_id").eq(col("product_channels.product_id")),
            )
            .select([
                col("customers.id").alias("id"),
                col("customers.email").alias("email"),
                db::raw!(AssertSqlSafe(full_name)).alias("full_name"),
                db::raw!("COUNT(*)").alias("reviews"),
            ])
            .filter(self.in_channels("customers.channel_id"))
            .filter(self.in_channels("product_channels.channel_id"))
            .filter(between("product_reviews.created_at", &self.start_date, &self.end_date))
            .filter(col("product_reviews.status").eq("approved"))
            .filter(col("customer_id").is_not_null())
            .group_by([
                "customers.id",
                "customers.email",
                "customers.first_name",
                "customers.last_name",
            ])
            .order_by(col("reviews").desc());

        rows(limited(query, limit)).await
    }

    /// `getGroupsWithMostCustomers($limit)`: customer models, so each carries the `image_url`
    /// `Customer` appends, which is `null` without an image.
    pub async fn groups_with_most_customers(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("customers")
            .left_join(
                "customer_groups",
                col("customers.customer_group_id").eq(col("customer_groups.id")),
            )
            .select([
                col("customer_groups.id").alias("id"),
                col("customer_groups.name").alias("group_name"),
                db::raw!("COUNT(*)").alias("total"),
            ])
            .filter(self.in_channels("channel_id"))
            .filter(between("customers.created_at", &self.start_date, &self.end_date))
            .group_by(["customer_groups.id", "customer_groups.name"])
            .order_by(col("total").desc());

        let mut groups = rows(limited(query, limit)).await?;
        for group in &mut groups {
            group.insert("image_url".to_owned(), Value::Null);
        }

        Ok(groups)
    }

    /// `getTotalCustomersOverTime($startDate, $endDate, $period)`.
    pub async fn total_customers_over_time(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        period: &str,
    ) -> laravel::Result<Vec<Value>> {
        self.window
            .over_time(self.customers(), "created_at", start, end, "COUNT(*)", period, false)
            .await
    }
}
