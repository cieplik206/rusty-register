//! Port of `Webkul\Shop\DataGrids\RMA`: the signed-in customer's return requests, and the orders
//! they may still raise one for.

use laravel::db::{self, Builder, Expr, col};
use serde_json::{Value, json};

use crate::admin::data_grids::rma::within_return_period;
use crate::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::models::rma::RMAStatus;
use crate::models::sales::Order;
use crate::rma::repository::can_cancel_rma;
use crate::shop::data_grids::orders::number;
use crate::support::core;
use crate::support::core::config::display;
use crate::support::php;
use crate::support::routes;
use crate::support::translator::trans;

/// Port of `Webkul\Shop\DataGrids\RMA\RMADataGrid`.
#[derive(Debug)]
pub struct RMADataGrid {
    /// `auth()->guard('customer')->user()->id`.
    pub customer_id: u32,
    /// `$this->rmaStatusRepository->all(['title as label', 'title as value'])`.
    pub status_options: Vec<Value>,
}

impl RMADataGrid {
    pub async fn data_grid(customer_id: u32) -> laravel::Result<DataGrid> {
        let status_options = RMAStatus::query()
            .get()
            .await?
            .into_iter()
            .map(|status| json!({ "label": status.title, "value": status.title }))
            .collect();

        Ok(DataGrid::new(Self {
            customer_id,
            status_options,
        }))
    }
}

fn route_with(name: &str, id: &Value) -> Value {
    json!(routes::url(name, vec![display(id).into()]).unwrap_or_default())
}

impl Grid for RMADataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Shop\\DataGrids\\RMA\\RMADataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("rma")
            .join("orders", col("orders.id").eq(col("rma.order_id")))
            .join("rma_items", col("rma_items.rma_id").eq(col("rma.id")))
            .left_join("rma_statuses", col("rma_statuses.id").eq(col("rma.rma_status_id")))
            .select([
                "rma.id",
                "rma.order_id",
                "rma.rma_status_id",
                "rma.created_at",
                "orders.increment_id",
                "orders.customer_email",
                "orders.status as order_status",
                "rma_statuses.title",
                "rma_statuses.color as rma_status_color",
            ])
            .add_select([Expr::from(db::raw!("SUM(rma_items.quantity)")).alias("total_quantity")])
            .filter(col("orders.customer_id").eq(self.customer_id))
            .group_by([
                "rma.id",
                "rma.order_id",
                "rma.rma_status_id",
                "rma.created_at",
                "orders.increment_id",
                "orders.customer_email",
                "orders.status",
                "rma_statuses.title",
                "rma_statuses.color",
            ]);

        grid.add_filter("id", "rma.id");
        grid.add_filter("order_id", "orders.increment_id");
        grid.add_filter("rma_status_title", "rma_statuses.title");
        grid.add_filter("customer_email", "orders.customer_email");
        grid.add_filter("created_at", "rma.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        let label = |key: &str| trans(&format!("shop::app.customers.account.rma.index.datagrid.{key}"), &[]);

        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "searchable": false,
            "sortable": true,
            "filterable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "order_id",
                "label": label("order-ref"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm text-blue-500\"><a href=\"{}\">#{}</a></span>",
                    display(&route_with("shop.customers.account.orders.view", &row["order_id"])),
                    display(&row["increment_id"])
                ))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "title",
                "label": label("rma-status"),
                "type": "string",
                "filterable_type": "dropdown",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_options": self.status_options,
            }))
            .closure(|row| {
                let color = match &row["rma_status_color"] {
                    Value::Null => String::new(),
                    color => display(color),
                };

                json!(format!(
                    "<p class=\"label-active\" style=\"background:{};\">{}</p>",
                    php::e(&color),
                    php::e(&display(&row["title"]))
                ))
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "total_quantity",
            "label": trans("shop::app.rma.guest.create.quantity", &[]),
            "type": "string",
            "sortable": true,
            "searchable": false,
            "filterable": false,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("create"),
            "type": "date",
            "sortable": true,
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-eye")),
            title: Some(Computed::Value(json!(trans(
                "shop::app.rma.customer-rma-index.view",
                &[]
            )))),
            method: Some("GET".to_owned()),
            url: Some(Computed::closure(|row| {
                route_with("shop.customers.account.rma.view", &row["id"])
            })),
            condition: None,
        });

        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-cancel")),
            title: Some(Computed::Value(json!(trans(
                "shop::app.rma.customer-rma-index.cancel",
                &[]
            )))),
            method: Some("POST".to_owned()),
            url: Some(Computed::closure(|row| {
                route_with("shop.customers.account.rma.cancel", &row["id"])
            })),
            condition: Some(Computed::closure(|row| {
                let status_id = row["rma_status_id"].as_u64().map(|id| id as u32);

                json!(can_cancel_rma(status_id))
            })),
        });

        Ok(())
    }
}

/// Port of `Webkul\Shop\DataGrids\RMA\OrderDataGrid`.
#[derive(Debug)]
pub struct RMAOrderDataGrid {
    /// `auth()->guard('customer')->user()->id`.
    pub customer_id: u32,
    /// The titles the customer's orders were paid under, as the payment filter's options: an
    /// order keeps the name of a method whose package is since disabled or removed.
    pub method_options: Vec<Value>,
}

impl RMAOrderDataGrid {
    pub async fn data_grid(customer_id: u32) -> laravel::Result<DataGrid> {
        let titles: Vec<String> = db::table("order_payment")
            .join("orders", col("orders.id").eq(col("order_payment.order_id")))
            .select(["order_payment.method_title"])
            .filter(col("orders.customer_id").eq(customer_id))
            .filter(col("order_payment.method_title").is_not_null())
            .distinct()
            .order_by(col("order_payment.method_title").asc())
            .pluck("order_payment.method_title")
            .await?;

        let method_options = titles
            .into_iter()
            .map(|title| json!({ "label": title, "value": title }))
            .collect();

        Ok(DataGrid::new(Self {
            customer_id,
            method_options,
        }))
    }
}

fn order_label(key: &str) -> String {
    trans(&format!("shop::app.customers.account.orders.{key}"), &[])
}

/// The status column's label badge.
fn status_label(status: &str) -> Value {
    let (class, key) = match status {
        Order::STATUS_PROCESSING => ("label-processing", "processing"),
        Order::STATUS_COMPLETED => ("label-active", "completed"),
        Order::STATUS_CANCELED => ("label-canceled", "canceled"),
        Order::STATUS_CLOSED => ("label-closed", "closed"),
        Order::STATUS_PENDING => ("label-pending", "pending"),
        Order::STATUS_PENDING_PAYMENT => ("label-pending", "pending-payment"),
        Order::STATUS_FRAUD => ("label-canceled", "fraud"),
        _ => return Value::Null,
    };

    json!(format!(
        "<p class=\"{class}\">{}</p>",
        order_label(&format!("status.{key}"))
    ))
}

impl Grid for RMAOrderDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Shop\\DataGrids\\RMA\\OrderDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let rma_items = db::sub(
            db::table("rma_items")
                .select(["order_item_id"])
                .add_select([Expr::from(db::raw!("SUM(quantity)")).alias("total_rma_qty")])
                .group_by(["order_item_id"]),
            "rma_items_agg",
        );

        let query = db::table("orders")
            .select([
                "orders.id",
                "orders.increment_id",
                "orders.status",
                "orders.created_at",
                "orders.grand_total",
                "orders.order_currency_code",
                "order_payment.method_title",
            ])
            .add_select([
                Expr::from(db::raw!("SUM(order_items.qty_ordered)")).alias("total_qty_ordered"),
                Expr::from(db::raw!("COALESCE(SUM(rma_items_agg.total_rma_qty), 0)")).alias("total_rma_qty"),
            ])
            .left_join("order_payment", col("orders.id").eq(col("order_payment.order_id")))
            .left_join("order_items", col("orders.id").eq(col("order_items.order_id")))
            .left_join(rma_items, col("order_items.id").eq(col("rma_items_agg.order_item_id")))
            .filter(col("orders.customer_id").eq(self.customer_id))
            .filter(col("orders.status").is_not_in([
                Order::STATUS_CANCELED,
                Order::STATUS_CLOSED,
                Order::STATUS_FRAUD,
                Order::STATUS_PENDING_PAYMENT,
            ]))
            .filter(col("order_items.rma_return_period").is_not_null())
            .filter(within_return_period())
            .group_by([
                "orders.id",
                "orders.increment_id",
                "orders.status",
                "orders.created_at",
                "orders.grand_total",
                "orders.order_currency_code",
                "order_payment.method_title",
            ])
            .having(db::raw!(
                "SUM(order_items.qty_ordered) > COALESCE(SUM(rma_items_agg.total_rma_qty), 0)"
            ));

        grid.add_filter("id", "orders.id");
        grid.add_filter("increment_id", "orders.increment_id");
        grid.add_filter("status", "orders.status");
        grid.add_filter("grand_total", "orders.grand_total");
        grid.add_filter("method_title", "order_payment.method_title");
        grid.add_filter("created_at", "orders.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "increment_id",
                "label": order_label("order-id"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm text-blue-500\"><a href=\"{}\">#{}</a></span>",
                    display(&route_with("shop.customers.account.orders.view", &row["increment_id"])),
                    display(&row["increment_id"])
                ))
            }),
        )?;

        let options: Vec<Value> = [
            (Order::STATUS_PROCESSING, "processing"),
            (Order::STATUS_COMPLETED, "completed"),
            (Order::STATUS_CANCELED, "canceled"),
            (Order::STATUS_CLOSED, "closed"),
            (Order::STATUS_PENDING, "pending"),
            (Order::STATUS_PENDING_PAYMENT, "pending-payment"),
            (Order::STATUS_FRAUD, "fraud"),
        ]
        .into_iter()
        .map(|(value, key)| json!({ "label": order_label(&format!("status.{key}")), "value": value }))
        .collect();

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": order_label("status.title"),
                "type": "string",
                "filterable_type": "dropdown",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_options": options,
            }))
            .closure(|row| status_label(&display(&row["status"]))),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "grand_total",
                "label": order_label("total"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                let currency = display(&row["order_currency_code"]);
                let price = core::current().format_price(Some(number(&row["grand_total"])), Some(&currency));

                json!(format!("<span class=\"text-sm\">{}</span>", php::e(&price)))
            }),
        )?;

        let method_options = self.method_options.clone();

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "method_title",
                "label": order_label("pay-via"),
                "type": "string",
                "filterable_type": "dropdown",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_options": method_options,
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm\">{}{}</span>",
                    trans("shop::app.customers.account.orders.pay-by", &[("method", "")]),
                    display(&row["method_title"])
                ))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "created_at",
                "label": order_label("order-date"),
                "type": "date",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_type": "date_range",
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm\">{}</span>",
                    display(&row["created_at"])
                ))
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-eye")),
            title: Some(Computed::Value(json!(order_label("action-view")))),
            method: Some("GET".to_owned()),
            url: Some(Computed::closure(|row| {
                route_with("shop.customers.account.orders.view", &row["id"])
            })),
            condition: None,
        });

        Ok(())
    }
}
