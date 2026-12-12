//! Port of `packages/Webkul/Admin/src/Helpers/Reporting.php`: the reports the admin's reporting
//! pages ask for, as graphs or as tables.

use laravel::time::Timestamp;
use serde_json::{Map, Value, json};

use super::cart::CartReporting;
use super::customer::CustomerReporting;
use super::product::ProductReporting;
use super::sale::SaleReporting;
use super::{Window, format_base_price, number, php_float, share, table, table_period, with_formatted_total};
use crate::support::core::config::display;
use crate::support::{core, php, routes};

/// The sales report types, `SaleController::$typeFunctions`.
pub const SALES_TYPES: &[&str] = &[
    "total-sales",
    "average-sales",
    "total-orders",
    "purchase-funnel",
    "abandoned-carts",
    "refunds",
    "tax-collected",
    "shipping-collected",
    "top-payment-methods",
    "sales-by-coupon",
];

/// The customer report types, `CustomerController::$typeFunctions`.
pub const CUSTOMER_TYPES: &[&str] = &[
    "total-customers",
    "customers-with-most-sales",
    "customers-with-most-orders",
    "customers-with-most-reviews",
    "top-customer-groups",
];

/// The product report types, `ProductController::$typeFunctions`.
pub const PRODUCT_TYPES: &[&str] = &[
    "total-sold-quantities",
    "total-products-added-to-wishlist",
    "top-selling-products-by-revenue",
    "top-selling-products-by-quantity",
    "products-with-most-reviews",
    "last-search-terms",
    "top-search-terms",
];

const SALES: &str = "admin::app.reporting.sales.index";
const CUSTOMERS: &str = "admin::app.reporting.customers.index";
const PRODUCTS: &str = "admin::app.reporting.products.index";

/// Rows as the JSON array PHP encodes a collection as.
fn array(rows: Vec<Map<String, Value>>) -> Value {
    Value::Array(rows.into_iter().map(Value::Object).collect())
}

/// `$row->progress = ($row->$key * 100) / $whole`, or `0` without a whole.
fn with_progress(rows: &mut [Map<String, Value>], key: &str, whole: f64) {
    for row in rows {
        let part = number(row.get(key).unwrap_or(&Value::Null));
        row.insert("progress".to_owned(), share(part, whole));
    }
}

/// `$row->formatted_total = core()->formatBasePrice($row->$key)`.
fn with_formatted(rows: &mut [Map<String, Value>], key: &str, formatted: &str) {
    for row in rows {
        let total = number(row.get(key).unwrap_or(&Value::Null));
        row.insert(formatted.to_owned(), json!(format_base_price(total)));
    }
}

/// `$method->title ?? core()->getConfigData('sales.payment_methods.'.$method->method.'.title')`,
/// else the method's code: a method whose package is since removed keeps a name in the report.
fn with_payment_title(rows: &mut [Map<String, Value>]) {
    for row in rows {
        if row.get("title").is_none_or(|title| display(title).is_empty()) {
            let method = display(row.get("method").unwrap_or(&Value::Null));
            let title = match core::try_current() {
                Some(core) => json!(crate::payment::display_title(&core, &method, None)),
                None => json!(method),
            };

            row.insert("title".to_owned(), title);
        }
    }
}

/// `Carbon::parse($createdAt)->translatedFormat('d M Y')` of a stored (UTC) time, in the
/// application's timezone.
fn stored_date(value: &Value, format: &str) -> String {
    let text = display(value);
    let parsed = laravel::time::civil::DateTime::strptime("%Y-%m-%d %H:%M:%S", &text)
        .ok()
        .and_then(|datetime| datetime.in_tz("UTC").ok())
        .and_then(|utc| utc.in_tz(&php::timezone()).ok());

    parsed.map(|date| php::date(format, &date)).unwrap_or_default()
}

/// A stored timestamp in the application's timezone, formatted as PHP's `date()` would.
pub fn local_date(timestamp: Option<Timestamp>, format: &str) -> String {
    timestamp
        .and_then(|timestamp| timestamp.in_tz(&php::timezone()).ok())
        .map(|date| php::date(format, &date))
        .unwrap_or_default()
}

/// Port of `Webkul\Admin\Helpers\Reporting`.
#[derive(Clone, Debug)]
pub struct Reporting {
    pub cart: CartReporting,
    pub sale: SaleReporting,
    pub product: ProductReporting,
    pub customer: CustomerReporting,
}

impl Reporting {
    /// The helpers of the request's reporting window.
    pub async fn new() -> laravel::Result<Self> {
        let window = Window::new().await?;

        Ok(Self {
            cart: window.clone().into(),
            sale: SaleReporting::new(window.clone()),
            product: ProductReporting::new(window.clone()),
            customer: CustomerReporting::new(window),
        })
    }

    /// `SaleController`'s report of the type, `None` when there is no such report.
    pub async fn sales(&self, kind: &str, as_table: bool) -> laravel::Result<Option<Value>> {
        Ok(Some(match kind {
            "total-sales" => self.total_sales_stats(as_table).await?,
            "average-sales" => self.average_sales_stats(as_table).await?,
            "total-orders" => self.total_orders_stats(as_table).await?,
            "purchase-funnel" => self.purchase_funnel_stats().await?,
            "abandoned-carts" => self.abandoned_carts_stats(as_table).await?,
            "refunds" => self.refunds_stats(as_table).await?,
            "tax-collected" => self.tax_collected_stats(as_table).await?,
            "shipping-collected" => self.shipping_collected_stats(as_table).await?,
            "top-payment-methods" => self.top_payment_methods(as_table).await?,
            "sales-by-coupon" => self.sales_by_coupon_stats(as_table).await?,
            _ => return Ok(None),
        }))
    }

    /// `CustomerController`'s report of the type.
    pub async fn customers(&self, kind: &str, as_table: bool) -> laravel::Result<Option<Value>> {
        Ok(Some(match kind {
            "total-customers" => self.total_customers_stats(as_table).await?,
            "customers-with-most-sales" => self.customers_with_most_sales(as_table).await?,
            "customers-with-most-orders" => self.customers_with_most_orders(as_table).await?,
            "customers-with-most-reviews" => self.customers_with_most_reviews(as_table).await?,
            "top-customer-groups" => self.top_customer_groups(as_table).await?,
            _ => return Ok(None),
        }))
    }

    /// `ProductController`'s report of the type.
    pub async fn products(&self, kind: &str, as_table: bool) -> laravel::Result<Option<Value>> {
        Ok(Some(match kind {
            "total-sold-quantities" => self.total_sold_quantities_stats(as_table).await?,
            "total-products-added-to-wishlist" => self.total_products_added_to_wishlist_stats(as_table).await?,
            "top-selling-products-by-revenue" => self.top_selling_products_by_revenue(as_table).await?,
            "top-selling-products-by-quantity" => self.top_selling_products_by_quantity(as_table).await?,
            "products-with-most-reviews" => self.products_with_most_reviews(as_table).await?,
            "last-search-terms" => self.last_search_terms(as_table).await?,
            "top-search-terms" => self.top_search_terms().await?,
            _ => return Ok(None),
        }))
    }

    /// The table of a sales figure over time, with each interval's total formatted.
    fn sales_over_time_table(records: Vec<Value>) -> Value {
        table(
            SALES,
            &[("label", "interval"), ("count", "orders"), ("formatted_total", "total")],
            with_formatted_total(records),
        )
    }

    /// `getTotalSalesStats($type)`.
    pub async fn total_sales_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let records = self.sale.current_total_sales_over_time(&table_period()).await?;

            return Ok(Self::sales_over_time_table(records));
        }

        Ok(json!({
            "sales": self.sale.total_sales_progress().await?.to_money_json(),
            "over_time": {
                "previous": self.sale.previous_total_sales_over_time().await?,
                "current": self.sale.current_total_sales_over_time("auto").await?,
            },
        }))
    }

    /// `getAverageSalesStats($type)`.
    pub async fn average_sales_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let records = self.sale.current_average_sales_over_time(&table_period()).await?;

            return Ok(Self::sales_over_time_table(records));
        }

        Ok(json!({
            "sales": self.sale.average_sales_progress().await?.to_money_json(),
            "over_time": {
                "previous": self.sale.previous_average_sales_over_time().await?,
                "current": self.sale.current_average_sales_over_time("auto").await?,
            },
        }))
    }

    /// `getTotalOrdersStats($type)`.
    pub async fn total_orders_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                SALES,
                &[("label", "interval"), ("count", "orders")],
                json!(self.sale.current_total_orders_over_time(&table_period()).await?),
            ));
        }

        Ok(json!({
            "orders": self.sale.total_orders_progress().await?.to_json(),
            "over_time": {
                "previous": self.sale.previous_total_orders_over_time().await?,
                "current": self.sale.current_total_orders_over_time("auto").await?,
            },
        }))
    }

    /// `getPurchaseFunnelStats()`.
    pub async fn purchase_funnel_stats(&self) -> laravel::Result<Value> {
        let (start, end) = (self.sale.start_date(), self.sale.end_date());

        let total_carts = self.cart.total_unique_carts_users(start, end).await?;
        let total_orders = self.sale.total_unique_orders_users(start, end).await?;

        let orders_progress = if total_carts > 0 {
            (total_orders * 100) as f64 / total_carts as f64
        } else {
            0.0
        };

        Ok(json!({
            "carts": {
                "total": total_carts,
                "progress": if total_carts != 0 { 100 } else { 0 },
            },
            "orders": {
                "total": total_orders,
                "progress": php_float(php::round(orders_progress.min(100.0), 1)),
            },
        }))
    }

    /// `getAbandonedCartsStats($type)`.
    pub async fn abandoned_carts_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                SALES,
                &[("id", "id"), ("name", "name"), ("count", "count")],
                array(self.cart.abandoned_cart_products(None).await?),
            ));
        }

        let total_abandoned_products = self.cart.total_abandoned_cart_products().await?;
        let mut products = self.cart.abandoned_cart_products(Some(5)).await?;
        with_progress(&mut products, "count", total_abandoned_products as f64);

        Ok(json!({
            "sales": self.cart.total_abandoned_sales_progress().await?.to_money_json(),
            "carts": self.cart.total_abandoned_carts_progress().await?.to_json(),
            "rate": self.cart.total_abandoned_cart_rate_progress().await?.to_json(),
            "products": array(products),
        }))
    }

    /// `getRefundsStats($type)`.
    pub async fn refunds_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let records = self.sale.current_refunds_over_time(&table_period()).await?;

            return Ok(Self::sales_over_time_table(records));
        }

        Ok(json!({
            "refunds": self.sale.refunds_progress().await?.to_money_json(),
            "over_time": {
                "previous": self.sale.previous_refunds_over_time().await?,
                "current": self.sale.current_refunds_over_time("auto").await?,
            },
        }))
    }

    /// `getTaxCollectedStats($type)`.
    pub async fn tax_collected_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let records = self.sale.current_tax_collected_over_time(&table_period()).await?;

            return Ok(Self::sales_over_time_table(records));
        }

        let tax_collected = self.sale.tax_collected_progress().await?;
        let mut categories = self.sale.top_tax_categories(Some(5)).await?;
        with_progress(&mut categories, "total", tax_collected.current);
        with_formatted(&mut categories, "total", "formatted_total");

        Ok(json!({
            "tax_collected": tax_collected.to_money_json(),
            "top_categories": array(categories),
            "over_time": {
                "previous": self.sale.previous_tax_collected_over_time().await?,
                "current": self.sale.current_tax_collected_over_time("auto").await?,
            },
        }))
    }

    /// `getShippingCollectedStats($type)`.
    pub async fn shipping_collected_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let records = self.sale.current_shipping_collected_over_time(&table_period()).await?;

            return Ok(Self::sales_over_time_table(records));
        }

        let shipping_collected = self.sale.shipping_collected_progress().await?;
        let mut methods = self.sale.top_shipping_methods(Some(5)).await?;
        with_progress(&mut methods, "total", shipping_collected.current);
        with_formatted(&mut methods, "total", "formatted_total");

        for method in &mut methods {
            let title = display(method.get("title").unwrap_or(&Value::Null));
            let first = title.split(" - ").next().unwrap_or_default().to_owned();
            method.insert("title".to_owned(), json!(first));
        }

        Ok(json!({
            "shipping_collected": shipping_collected.to_money_json(),
            "top_methods": array(methods),
            "over_time": {
                "previous": self.sale.previous_shipping_collected_over_time().await?,
                "current": self.sale.current_shipping_collected_over_time("auto").await?,
            },
        }))
    }

    /// `getTopPaymentMethods($type)`.
    pub async fn top_payment_methods(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let mut records = self.sale.top_payment_methods(None).await?;
            with_formatted(&mut records, "base_total", "formatted_total");
            with_payment_title(&mut records);

            return Ok(table(
                SALES,
                &[
                    ("title", "payment-method"),
                    ("total", "orders"),
                    ("formatted_total", "total"),
                ],
                array(records),
            ));
        }

        let total_orders = self.sale.total_orders_progress().await?;
        let mut methods = self.sale.top_payment_methods(Some(5)).await?;
        with_progress(&mut methods, "total", total_orders.current as f64);
        with_formatted(&mut methods, "base_total", "formatted_total");
        with_payment_title(&mut methods);

        Ok(array(methods))
    }

    /// The `$decorate` closure of `getSalesByCouponStats`: the formatted totals and the link to
    /// the coupon's cart rule.
    fn decorate_coupons(coupons: &mut [Map<String, Value>]) -> laravel::Result<()> {
        with_formatted(coupons, "base_total", "formatted_total");
        with_formatted(coupons, "base_discount_total", "formatted_discount_total");

        for coupon in coupons {
            let link = match coupon.get("cart_rule_id").filter(|id| !id.is_null()) {
                Some(id) if number(id) != 0.0 => json!(routes::url(
                    "admin.marketing.promotions.cart_rules.edit",
                    vec![display(id).into()]
                )?),
                _ => Value::Null,
            };

            coupon.insert("link".to_owned(), link);
        }

        Ok(())
    }

    /// `getSalesByCouponStats($type)`.
    pub async fn sales_by_coupon_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let mut orders = self.sale.coupon_orders().await?;
            Self::decorate_coupons(&mut orders)?;

            for order in &mut orders {
                let id = display(order.get("id").unwrap_or(&Value::Null));
                order.insert(
                    "order_link".to_owned(),
                    json!(routes::url("admin.sales.orders.view", vec![id.into()])?),
                );

                let created_at = order.get("created_at").cloned().unwrap_or(Value::Null);
                let formatted = if created_at.is_null() {
                    String::new()
                } else {
                    stored_date(&created_at, "d M Y")
                };
                order.insert("formatted_created_at".to_owned(), json!(formatted));
            }

            return Ok(json!({
                "columns": [
                    { "key": "increment_id", "label": trans("order-id"), "link": "order_link" },
                    { "key": "coupon_code", "label": trans("coupon-code"), "link": "link" },
                    { "key": "customer_email", "label": trans("email") },
                    { "key": "formatted_discount_total", "label": trans("discount") },
                    { "key": "formatted_total", "label": trans("total") },
                    { "key": "formatted_created_at", "label": trans("date") },
                ],
                "records": array(orders),
            }));
        }

        let coupon_discount = self.sale.coupon_discount_progress().await?;
        let mut coupons = self.sale.top_coupons(Some(5)).await?;
        Self::decorate_coupons(&mut coupons)?;
        with_progress(&mut coupons, "base_discount_total", coupon_discount.current);

        Ok(array(coupons))
    }

    /// `getTotalCustomersStats($type)`.
    pub async fn total_customers_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                CUSTOMERS,
                &[("label", "interval"), ("total", "customers")],
                json!(self.customer.current_total_customers_over_time(&table_period()).await?),
            ));
        }

        Ok(json!({
            "customers": self.customer.total_customers_progress().await?.to_json(),
            "over_time": {
                "previous": self.customer.previous_total_customers_over_time().await?,
                "current": self.customer.current_total_customers_over_time("auto").await?,
            },
        }))
    }

    /// `getCustomersWithMostSales($type)`.
    pub async fn customers_with_most_sales(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            let mut records = self.customer.customers_with_most_sales(None).await?;
            with_formatted(&mut records, "total", "formatted_total");

            return Ok(table(
                CUSTOMERS,
                &[("full_name", "name"), ("email", "email"), ("formatted_total", "total")],
                array(records),
            ));
        }

        let total_sales = self.sale.total_sales_progress().await?;
        let mut customers = self.customer.customers_with_most_sales(Some(5)).await?;
        with_progress(&mut customers, "total", total_sales.current);
        with_formatted(&mut customers, "total", "formatted_total");

        Ok(array(customers))
    }

    /// `getCustomersWithMostOrders($type)`.
    pub async fn customers_with_most_orders(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                CUSTOMERS,
                &[("full_name", "name"), ("email", "email"), ("orders", "orders")],
                array(self.customer.customers_with_most_orders(None).await?),
            ));
        }

        let total_orders = self.sale.total_orders_progress().await?;
        let mut customers = self.customer.customers_with_most_orders(Some(5)).await?;
        with_progress(&mut customers, "orders", total_orders.current as f64);

        Ok(array(customers))
    }

    /// `getCustomersWithMostReviews($type)`.
    pub async fn customers_with_most_reviews(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                CUSTOMERS,
                &[("full_name", "name"), ("email", "email"), ("reviews", "reviews")],
                array(self.customer.customers_with_most_reviews(None).await?),
            ));
        }

        let total_reviews = self.customer.total_reviews_progress().await?;
        let mut customers = self.customer.customers_with_most_reviews(Some(5)).await?;
        with_progress(&mut customers, "reviews", total_reviews.current as f64);

        Ok(array(customers))
    }

    /// `getTopCustomerGroups($type)`.
    pub async fn top_customer_groups(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                CUSTOMERS,
                &[("group_name", "name"), ("total", "customers")],
                array(self.customer.groups_with_most_customers(None).await?),
            ));
        }

        let total_customers = self.customer.total_customers_progress().await?;
        let mut groups = self.customer.groups_with_most_customers(Some(5)).await?;
        with_progress(&mut groups, "total", total_customers.current as f64);

        Ok(array(groups))
    }

    /// `getTotalSoldQuantitiesStats($type)`.
    pub async fn total_sold_quantities_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[("label", "interval"), ("total", "quantities")],
                json!(
                    self.product
                        .current_total_sold_quantities_over_time(&table_period())
                        .await?
                ),
            ));
        }

        Ok(json!({
            "quantities": self.product.total_sold_quantities_progress().await?.to_json(),
            "over_time": {
                "previous": self.product.previous_total_sold_quantities_over_time().await?,
                "current": self.product.current_total_sold_quantities_over_time("auto").await?,
            },
        }))
    }

    /// `getTotalProductsAddedToWishlistStats($type)`.
    pub async fn total_products_added_to_wishlist_stats(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[("label", "interval"), ("total", "total")],
                json!(
                    self.product
                        .current_total_products_added_to_wishlist_over_time(&table_period())
                        .await?
                ),
            ));
        }

        Ok(json!({
            "wishlist": self.product.total_products_added_to_wishlist_progress().await?.to_json(),
            "over_time": {
                "previous": self.product.previous_total_products_added_to_wishlist_over_time().await?,
                "current": self.product.current_total_products_added_to_wishlist_over_time("auto").await?,
            },
        }))
    }

    /// `getTopSellingProductsByRevenue($type)`.
    pub async fn top_selling_products_by_revenue(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[
                    ("id", "id"),
                    ("name", "name"),
                    ("formatted_price", "price"),
                    ("formatted_revenue", "revenue"),
                ],
                array(self.product.top_selling_products_by_revenue(None).await?),
            ));
        }

        let total_sales = self.sale.sub_total_sales_progress().await?;
        let mut products = self.product.top_selling_products_by_revenue(Some(5)).await?;
        with_progress(&mut products, "revenue", total_sales.current);
        with_formatted(&mut products, "revenue", "formatted_revenue");

        Ok(array(products))
    }

    /// `getTopSellingProductsByQuantity($type)`.
    pub async fn top_selling_products_by_quantity(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[("id", "id"), ("name", "name"), ("total_qty_ordered", "quantities")],
                array(self.product.top_selling_products_by_quantity(None).await?),
            ));
        }

        let total_sold_quantities = self.product.total_sold_quantities_progress().await?;
        let mut products = self.product.top_selling_products_by_quantity(Some(5)).await?;
        with_progress(&mut products, "total_qty_ordered", total_sold_quantities.current as f64);

        Ok(array(products))
    }

    /// `getProductsWithMostReviews($type)`.
    pub async fn products_with_most_reviews(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[("product_id", "id"), ("product_name", "name"), ("reviews", "reviews")],
                array(self.product.products_with_most_reviews(None).await?),
            ));
        }

        let total_reviews = self.product.total_reviews_progress().await?;
        let mut products = self.product.products_with_most_reviews(Some(5)).await?;
        with_progress(&mut products, "reviews", total_reviews.current as f64);

        Ok(array(products))
    }

    /// `getLastSearchTerms($type)`.
    pub async fn last_search_terms(&self, as_table: bool) -> laravel::Result<Value> {
        if as_table {
            return Ok(table(
                PRODUCTS,
                &[
                    ("id", "id"),
                    ("term", "search-term"),
                    ("results", "results"),
                    ("uses", "uses"),
                    ("channel_id", "channel"),
                    ("locale", "locale"),
                ],
                array(self.product.last_search_terms(None).await?),
            ));
        }

        Ok(array(self.product.last_search_terms(Some(5)).await?))
    }

    /// `getTopSearchTerms($type)`, which has no table.
    pub async fn top_search_terms(&self) -> laravel::Result<Value> {
        Ok(array(self.product.top_search_terms(Some(5)).await?))
    }

    /// `getDateRange()`.
    pub fn date_range(&self) -> Value {
        let date = |date| php::date("d M Y", date);

        json!({
            "previous": format!("{} - {}", date(self.sale.last_start_date()), date(self.sale.last_end_date())),
            "current": format!("{} - {}", date(self.sale.start_date()), date(self.sale.end_date())),
        })
    }
}

/// `trans('admin::app.reporting.sales.index.<key>')`.
fn trans(key: &str) -> String {
    crate::support::translator::trans(&format!("{SALES}.{key}"), &[])
}
