//! Port of `packages/Webkul/Admin/src/Helpers/Reporting/Sale.php`.

use std::ops::Deref;

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use laravel::time::ZonedDateTime;
use serde_json::{Map, Value};

use super::{Progress, Window, aggregate, between, count, limited, rows, sum};
use crate::models::sales::Order;

/// `base_grand_total_invoiced - base_grand_total_refunded`: what an order earned.
const SALES: &str = "base_grand_total_invoiced - base_grand_total_refunded";
const SUB_TOTAL_SALES: &str = "base_sub_total_invoiced - base_sub_total_refunded";
const REFUNDS: &str = "base_grand_total_refunded";
const TAX_COLLECTED: &str = "base_tax_amount_invoiced - base_tax_amount_refunded";
const SHIPPING_COLLECTED: &str = "base_shipping_invoiced - base_shipping_refunded";
const COUPON_DISCOUNT: &str = "base_discount_invoiced - base_discount_refunded";

/// Port of `Webkul\Admin\Helpers\Reporting\Sale`: order figures for a reporting window.
#[derive(Clone, Debug)]
pub struct SaleReporting {
    pub window: Window,
}

impl Deref for SaleReporting {
    type Target = Window;

    fn deref(&self) -> &Window {
        &self.window
    }
}

impl SaleReporting {
    pub fn new(window: Window) -> Self {
        Self { window }
    }

    fn orders(&self) -> Builder {
        db::table("orders").filter(self.in_channels("channel_id"))
    }

    fn orders_between(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> Builder {
        self.orders().filter(between("created_at", start, end))
    }

    async fn total_of(&self, expression: &str, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<f64> {
        sum(self.orders_between(start, end), expression).await
    }

    async fn progress_of(&self, expression: &str) -> laravel::Result<Progress<f64>> {
        Ok(Progress::new(
            self.total_of(expression, &self.last_start_date, &self.last_end_date)
                .await?,
            self.total_of(expression, &self.start_date, &self.end_date).await?,
        ))
    }

    async fn today_progress_of(&self, expression: &str) -> laravel::Result<Progress<f64>> {
        let (yesterday_start, yesterday_end) = super::yesterday()?;
        let (today_start, today_end) = super::today()?;

        Ok(Progress::new(
            self.total_of(expression, &yesterday_start, &yesterday_end).await?,
            self.total_of(expression, &today_start, &today_end).await?,
        ))
    }

    /// `getOverTimeStats($startDate, $endDate, $valueColumn, $period)`.
    pub async fn over_time_stats(
        &self,
        start: &ZonedDateTime,
        end: &ZonedDateTime,
        value: &str,
        period: &str,
    ) -> laravel::Result<Vec<Value>> {
        self.window
            .over_time(self.orders(), "created_at", start, end, value, period, true)
            .await
    }

    /// The previous and the current window's figures over time, as `getPrevious*OverTime()` and
    /// `getCurrent*OverTime()` read them.
    async fn previous_over_time(&self, value: &str) -> laravel::Result<Vec<Value>> {
        self.over_time_stats(&self.last_start_date, &self.last_end_date, value, "auto")
            .await
    }

    async fn current_over_time(&self, value: &str, period: &str) -> laravel::Result<Vec<Value>> {
        self.over_time_stats(&self.start_date, &self.end_date, value, period)
            .await
    }

    /// `getTotalOrdersProgress()`.
    pub async fn total_orders_progress(&self) -> laravel::Result<Progress<i64>> {
        Ok(Progress::new(
            self.total_orders(&self.last_start_date, &self.last_end_date).await?,
            self.total_orders(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getPreviousTotalOrdersOverTime()`.
    pub async fn previous_total_orders_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time("COUNT(*)").await
    }

    /// `getCurrentTotalOrdersOverTime($period)`.
    pub async fn current_total_orders_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time("COUNT(*)", period).await
    }

    /// `getTotalOrders($startDate, $endDate)`.
    pub async fn total_orders(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        count(self.orders_between(start, end)).await
    }

    /// `getTodayOrdersProgress()`.
    pub async fn today_orders_progress(&self) -> laravel::Result<Progress<i64>> {
        let (yesterday_start, yesterday_end) = super::yesterday()?;
        let (today_start, today_end) = super::today()?;

        Ok(Progress::new(
            self.total_orders(&yesterday_start, &yesterday_end).await?,
            self.total_orders(&today_start, &today_end).await?,
        ))
    }

    /// `getTodayOrders()`, with their addresses, payment and items.
    pub async fn today_orders(&self) -> laravel::Result<Vec<Order>> {
        let (today_start, today_end) = super::today()?;

        Order::query()
            .with((Order::addresses, Order::billing_address, Order::payment, Order::items))
            .filter(Order::channel_id.is_in(&self.channel_ids))
            .filter(Order::created_at.between(today_start.timestamp(), today_end.timestamp()))
            .order_by(Order::id)
            .get()
            .await
    }

    /// `getTotalSalesProgress()`.
    pub async fn total_sales_progress(&self) -> laravel::Result<Progress<f64>> {
        self.progress_of(SALES).await
    }

    /// `getSubTotalSalesProgress()`.
    pub async fn sub_total_sales_progress(&self) -> laravel::Result<Progress<f64>> {
        self.progress_of(SUB_TOTAL_SALES).await
    }

    /// `getTodaySalesProgress()`.
    pub async fn today_sales_progress(&self) -> laravel::Result<Progress<f64>> {
        self.today_progress_of(SALES).await
    }

    /// `getTotalSales($startDate, $endDate)`.
    pub async fn total_sales(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<f64> {
        self.total_of(SALES, start, end).await
    }

    /// `getPreviousTotalSalesOverTime()`.
    pub async fn previous_total_sales_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time(&format!("SUM({SALES})")).await
    }

    /// `getCurrentTotalSalesOverTime($period)`.
    pub async fn current_total_sales_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time(&format!("SUM({SALES})"), period).await
    }

    /// `getAverageSalesProgress()`: `null` for a window without orders.
    pub async fn average_sales_progress(&self) -> laravel::Result<Progress<Option<f64>>> {
        Ok(Progress::new(
            self.average_sales(&self.last_start_date, &self.last_end_date).await?,
            self.average_sales(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getAverageSales($startDate, $endDate)`.
    pub async fn average_sales(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<Option<f64>> {
        aggregate(self.orders_between(start, end), &format!("AVG({SALES})")).await
    }

    /// `getPreviousAverageSalesOverTime()`.
    pub async fn previous_average_sales_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time(&format!("AVG({SALES})")).await
    }

    /// `getCurrentAverageSalesOverTime($period)`.
    pub async fn current_average_sales_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time(&format!("AVG({SALES})"), period).await
    }

    /// `getRefundsProgress()`.
    pub async fn refunds_progress(&self) -> laravel::Result<Progress<f64>> {
        self.progress_of(REFUNDS).await
    }

    /// `getPreviousRefundsOverTime()`.
    pub async fn previous_refunds_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time(&format!("SUM({REFUNDS})")).await
    }

    /// `getCurrentRefundsOverTime($period)`.
    pub async fn current_refunds_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time(&format!("SUM({REFUNDS})"), period).await
    }

    /// `getTaxCollectedProgress()`.
    pub async fn tax_collected_progress(&self) -> laravel::Result<Progress<f64>> {
        self.progress_of(TAX_COLLECTED).await
    }

    /// `getPreviousTaxCollectedOverTime()`.
    pub async fn previous_tax_collected_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time(&format!("SUM({TAX_COLLECTED})")).await
    }

    /// `getCurrentTaxCollectedOverTime($period)`.
    pub async fn current_tax_collected_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time(&format!("SUM({TAX_COLLECTED})"), period).await
    }

    /// `getTopTaxCategories($limit)`.
    pub async fn top_tax_categories(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("order_items")
            .left_join("orders", col("order_items.order_id").eq(col("orders.id")))
            .left_join(
                "tax_categories",
                col("order_items.tax_category_id").eq(col("tax_categories.id")),
            )
            .select([
                col("tax_categories.id").alias("tax_category_id"),
                col("tax_categories.name").alias("name"),
                db::raw!("SUM(order_items.base_tax_amount_invoiced - order_items.base_tax_amount_refunded)")
                    .alias("total"),
            ])
            .filter(self.in_channels("orders.channel_id"))
            .filter(between("order_items.created_at", &self.start_date, &self.end_date))
            .filter(col("tax_category_id").is_not_null())
            .group_by(["tax_categories.id", "tax_categories.name"])
            .order_by(col("total").desc());

        rows(limited(query, limit)).await
    }

    /// `getShippingCollectedProgress()`.
    pub async fn shipping_collected_progress(&self) -> laravel::Result<Progress<f64>> {
        self.progress_of(SHIPPING_COLLECTED).await
    }

    /// `getPreviousShippingCollectedOverTime()`.
    pub async fn previous_shipping_collected_over_time(&self) -> laravel::Result<Vec<Value>> {
        self.previous_over_time(&format!("SUM({SHIPPING_COLLECTED})")).await
    }

    /// `getCurrentShippingCollectedOverTime($period)`.
    pub async fn current_shipping_collected_over_time(&self, period: &str) -> laravel::Result<Vec<Value>> {
        self.current_over_time(&format!("SUM({SHIPPING_COLLECTED})"), period)
            .await
    }

    /// `getTopShippingMethods($limit)`.
    pub async fn top_shipping_methods(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .orders()
            .select([
                col("shipping_title").alias("title"),
                db::raw!(AssertSqlSafe(format!("SUM({SHIPPING_COLLECTED})"))).alias("total"),
            ])
            .filter(between("created_at", &self.start_date, &self.end_date))
            .filter(col("shipping_method").is_not_null())
            .group_by(["shipping_method", "shipping_title"])
            .order_by(col("total").desc());

        rows(limited(query, limit)).await
    }

    /// `getCouponDiscountProgress()`.
    pub async fn coupon_discount_progress(&self) -> laravel::Result<Progress<f64>> {
        Ok(Progress::new(
            self.coupon_discount(&self.last_start_date, &self.last_end_date).await?,
            self.coupon_discount(&self.start_date, &self.end_date).await?,
        ))
    }

    /// `getCouponDiscount($startDate, $endDate)`.
    pub async fn coupon_discount(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<f64> {
        sum(
            self.orders_between(start, end).filter(col("coupon_code").is_not_null()),
            COUPON_DISCOUNT,
        )
        .await
    }

    /// The orders of the window that used a coupon code, joined to the coupons.
    fn coupon_orders_query(&self) -> Builder {
        db::table("orders")
            .left_join(
                "cart_rule_coupons",
                col("orders.coupon_code").eq(col("cart_rule_coupons.code")),
            )
            .filter(self.in_channels("orders.channel_id"))
            .filter(between("orders.created_at", &self.start_date, &self.end_date))
            .filter(col("orders.coupon_code").is_not_null())
            .filter(col("orders.coupon_code").ne(""))
    }

    /// `getCouponOrders()`.
    pub async fn coupon_orders(&self) -> laravel::Result<Vec<Map<String, Value>>> {
        rows(
            self.coupon_orders_query()
                .select([
                    col("orders.id").alias("id"),
                    col("orders.increment_id").alias("increment_id"),
                    col("orders.coupon_code").alias("coupon_code"),
                    col("orders.customer_email").alias("customer_email"),
                    col("orders.created_at").alias("created_at"),
                    db::raw!("MAX(cart_rule_coupons.cart_rule_id)").alias("cart_rule_id"),
                    db::raw!("(orders.base_grand_total_invoiced - orders.base_grand_total_refunded)")
                        .alias("base_total"),
                    db::raw!("(orders.base_discount_invoiced - orders.base_discount_refunded)")
                        .alias("base_discount_total"),
                ])
                .group_by(["orders.id"])
                .order_by(col("orders.created_at").desc()),
        )
        .await
    }

    /// `getTopCoupons($limit)`.
    pub async fn top_coupons(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = self
            .coupon_orders_query()
            .select([
                col("orders.coupon_code").alias("coupon_code"),
                db::raw!("MAX(cart_rule_coupons.cart_rule_id)").alias("cart_rule_id"),
                db::raw!("COUNT(*)").alias("total"),
                db::raw!("SUM(orders.base_grand_total_invoiced - orders.base_grand_total_refunded)")
                    .alias("base_total"),
                db::raw!("SUM(orders.base_discount_invoiced - orders.base_discount_refunded)")
                    .alias("base_discount_total"),
            ])
            .group_by(["orders.coupon_code"])
            .order_by(col("total").desc());

        rows(limited(query, limit)).await
    }

    /// `getTopPaymentMethods($limit)`.
    pub async fn top_payment_methods(&self, limit: Option<u64>) -> laravel::Result<Vec<Map<String, Value>>> {
        let query = db::table("orders")
            .left_join("order_payment", col("orders.id").eq(col("order_payment.order_id")))
            .select([
                col("method").alias("method"),
                col("method_title").alias("title"),
                db::raw!("COUNT(*)").alias("total"),
                db::raw!("SUM(base_grand_total)").alias("base_total"),
            ])
            .filter(self.in_channels("orders.channel_id"))
            .filter(between("orders.created_at", &self.start_date, &self.end_date))
            .group_by(["method", "method_title"])
            .order_by(col("total").desc());

        rows(limited(query, limit)).await
    }

    /// `getTotalPendingInvoicesAmount()`: `InvoiceRepository::getTotalPendingInvoicesAmount()`.
    pub async fn total_pending_invoices_amount(&self) -> laravel::Result<f64> {
        sum(db::table("invoices").filter(col("state").eq("pending")), "grand_total").await
    }

    /// `getTotalUniqueOrdersUsers($startDate, $endDate)`.
    pub async fn total_unique_orders_users(&self, start: &ZonedDateTime, end: &ZonedDateTime) -> laravel::Result<i64> {
        let users = rows(
            self.orders_between(start, end)
                .select(["customer_email", "customer_id"])
                .group_by(["customer_email", "customer_id"]),
        )
        .await?;

        Ok(users.len() as i64)
    }
}
