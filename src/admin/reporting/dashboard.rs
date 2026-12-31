//! Port of `packages/Webkul/Admin/src/Helpers/Dashboard.php`: the figures of the admin dashboard.

use laravel::db::{self, col};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::customer::CustomerReporting;
use super::facade::local_date;
use super::product::{ProductReporting, product_price};
use super::sale::SaleReporting;
use super::{Window, base_image_url, format_base_price, number, php_float, product_images};
use crate::models::product::Product;
use crate::models::sales::Order;
use crate::support::{core, php, translator};

/// The dashboard's stats, `DashboardController::$typeFunctions`.
pub const STAT_TYPES: &[&str] = &[
    "over-all",
    "today",
    "stock-threshold-products",
    "total-sales",
    "top-selling-products",
    "top-customers",
];

fn decimal(value: Option<&Decimal>) -> f64 {
    value.and_then(Decimal::to_f64).unwrap_or_default()
}

/// Port of `Webkul\Admin\Helpers\Dashboard`.
#[derive(Clone, Debug)]
pub struct Dashboard {
    pub sale: SaleReporting,
    pub product: ProductReporting,
    pub customer: CustomerReporting,
}

impl Dashboard {
    /// The helpers of the request's reporting window.
    pub async fn new() -> laravel::Result<Self> {
        let window = Window::new().await?;

        Ok(Self {
            sale: SaleReporting::new(window.clone()),
            product: ProductReporting::new(window.clone()),
            customer: CustomerReporting::new(window),
        })
    }

    /// The stats of the type, `None` when there are no such stats.
    pub async fn stats(&self, kind: &str) -> laravel::Result<Option<Value>> {
        Ok(Some(match kind {
            "over-all" => self.over_all_stats().await?,
            "today" => self.today_stats().await?,
            "stock-threshold-products" => self.stock_threshold_products().await?,
            "total-sales" => self.sales_stats().await?,
            "top-selling-products" => self.top_selling_products().await?,
            "top-customers" => self.top_customers().await?,
            _ => return Ok(None),
        }))
    }

    /// `getOverAllStats()`.
    pub async fn over_all_stats(&self) -> laravel::Result<Value> {
        let unpaid = self.sale.total_pending_invoices_amount().await?;

        Ok(json!({
            "total_customers": self.customer.total_customers_progress().await?.to_json(),
            "total_orders": self.sale.total_orders_progress().await?.to_json(),
            "total_sales": self.sale.total_sales_progress().await?.to_money_json(),
            "avg_sales": self.sale.average_sales_progress().await?.to_money_json(),
            "total_unpaid_invoices": {
                "total": php_float(unpaid),
                "formatted_total": format_base_price(unpaid),
            },
        }))
    }

    /// `getTodayStats()`.
    pub async fn today_stats(&self) -> laravel::Result<Value> {
        let mut orders = Vec::new();
        for order in self.sale.today_orders().await? {
            orders.push(today_order(&order).await?);
        }

        Ok(json!({
            "total_sales": self.sale.today_sales_progress().await?.to_money_json(),
            "total_orders": self.sale.today_orders_progress().await?.to_json(),
            "total_customers": self.customer.today_customers_progress().await?.to_json(),
            "orders": orders,
        }))
    }

    /// `getStockThresholdProducts()`.
    pub async fn stock_threshold_products(&self) -> laravel::Result<Value> {
        let mut products = Vec::new();

        for inventory in self.product.stock_threshold_products(Some(5)).await? {
            let product_id = inventory
                .get("product_id")
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok())
                .unwrap_or_default();
            let product = Product::find(product_id).await?;

            let price = product_price(product.as_ref()).await?;
            let (sku, name, image) = match &product {
                Some(product) => (
                    json!(product.sku),
                    product.attribute_value("name").await?,
                    base_image_url(&product_images(product.id).await?),
                ),
                None => (Value::Null, Value::Null, Value::Null),
            };

            products.push(json!({
                "id": product_id,
                "sku": sku,
                "name": name,
                "formatted_price": format_base_price(number(&price)),
                "price": price,
                "total_qty": inventory.get("total_qty").cloned().unwrap_or(Value::Null),
                "image": image,
            }));
        }

        Ok(Value::Array(products))
    }

    /// `getSalesStats()`.
    pub async fn sales_stats(&self) -> laravel::Result<Value> {
        Ok(json!({
            "total_orders": self.sale.total_orders_progress().await?.to_json(),
            "total_sales": self.sale.total_sales_progress().await?.to_money_json(),
            "over_time": self.sale.current_total_sales_over_time("auto").await?,
        }))
    }

    /// `getTopSellingProducts()`.
    pub async fn top_selling_products(&self) -> laravel::Result<Value> {
        let products = self.product.top_selling_products_by_revenue(Some(5)).await?;

        Ok(Value::Array(products.into_iter().map(Value::Object).collect()))
    }

    /// `getTopCustomers()`.
    pub async fn top_customers(&self) -> laravel::Result<Value> {
        let mut customers = self.customer.customers_with_most_sales(Some(5)).await?;
        for customer in &mut customers {
            let total = number(customer.get("total").unwrap_or(&Value::Null));
            customer.insert("formatted_total".to_owned(), json!(format_base_price(total)));
        }

        Ok(Value::Array(customers.into_iter().map(Value::Object).collect()))
    }

    /// `getStartDate()`.
    pub fn start_date(&self) -> &laravel::time::ZonedDateTime {
        self.sale.start_date()
    }

    /// `getEndDate()`.
    pub fn end_date(&self) -> &laravel::time::ZonedDateTime {
        self.sale.end_date()
    }

    /// `getDateRange()`.
    pub fn date_range(&self) -> String {
        format!(
            "{} - {}",
            php::date("d M", self.start_date()),
            php::date("d M", self.end_date())
        )
    }
}

/// `core()->countryName($code)`: the country's name in the current locale.
async fn country_name(code: &str) -> laravel::Result<String> {
    let locale = translator::locale();

    let translated = db::table("country_translations")
        .join(
            "countries",
            col("country_translations.country_id").eq(col("countries.id")),
        )
        .filter(col("countries.code").eq(code))
        .filter(col("country_translations.locale").eq(locale.as_str()))
        .value::<String>("country_translations.name")
        .await?;

    if let Some(name) = translated {
        return Ok(name);
    }

    Ok(db::table("countries")
        .filter(col("code").eq(code))
        .value::<String>("name")
        .await?
        .unwrap_or_default())
}

/// An order of today as `getTodayStats()` maps it, with its items rendered as the orders grid
/// shows them.
async fn today_order(order: &Order) -> laravel::Result<Value> {
    let payment = (*order.payment).as_ref();
    let method = payment.map(|payment| payment.method.clone()).unwrap_or_default();
    let stored_title = payment.and_then(|payment| payment.method_title.as_deref());
    let payment_method = match core::try_current() {
        Some(core) if payment.is_some() => json!(crate::payment::display_title(&core, &method, stored_title)),
        _ => Value::Null,
    };

    let billing_address = match (*order.billing_address).as_ref() {
        Some(address) => {
            let country = match address.country.as_deref().filter(|country| !country.is_empty()) {
                Some(country) => format!(", {}", country_name(country).await?),
                None => String::new(),
            };

            format!("{}{country}", address.city)
        }
        None => String::new(),
    };

    let mut items = Vec::new();
    for item in order.items.iter() {
        let product = match item.product_id {
            Some(id) => Product::find(id).await?,
            None => None,
        };
        let images = match &product {
            Some(product) => product_images(product.id).await?,
            None => Vec::new(),
        };

        let mut row = Map::new();
        row.insert("id".to_owned(), json!(item.id));
        row.insert("qty_ordered".to_owned(), json!(item.qty_ordered));
        row.insert(
            "product".to_owned(),
            product.map_or(
                Value::Null,
                |_| json!({ "base_image_url": base_image_url(&images), "images": images }),
            ),
        );
        items.push(Value::Object(row));
    }

    let items_html = view(
        "admin.sales.orders.items",
        json!({ "order": { "id": order.id, "items": items } }),
    )
    .render()?
    .into_string();

    let base_grand_total = decimal(order.base_grand_total.as_ref());

    Ok(json!({
        "id": order.id,
        "increment_id": order.increment_id,
        "status": order.status,
        "status_label": order.status_label(),
        "payment_method": payment_method,
        "base_grand_total": order.base_grand_total,
        "formatted_base_grand_total": format_base_price(base_grand_total),
        "channel_name": order.channel_name,
        "customer_email": order.customer_email,
        "customer_name": order.customer_full_name(),
        "items": items_html,
        "billing_address": billing_address,
        "created_at": local_date(order.created_at, "d M Y, H:i:s"),
    }))
}
