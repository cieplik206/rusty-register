//! Port of `Webkul\Admin\DataGrids\Sales\RMA\OrderRMADataGrid`: the orders a return request may
//! still be raised for, within their items' return period.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Expr, col};
use serde_json::{Value, json};

use super::{concat_name, row_route, truthy, within_return_period};
use crate::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::models::sales::{Order, OrderPayment};
use crate::shop::data_grids::orders::number;
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::translator::trans;

#[derive(Debug)]
pub struct OrderRMADataGrid {
    /// `OrderPayment::distinct()->get(['method_title'])` as filter options.
    method_options: Vec<Value>,
}

impl OrderRMADataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        let mut titles: Vec<Option<String>> = Vec::new();

        for title in OrderPayment::query().pluck(OrderPayment::method_title).await? {
            if !titles.contains(&title) {
                titles.push(title);
            }
        }

        let method_options = titles
            .into_iter()
            .map(|title| json!({ "label": title, "value": title }))
            .collect();

        Ok(DataGrid::new(Self { method_options }))
    }
}

fn rma_label(key: &str) -> String {
    trans(&format!("admin::app.sales.rma.all-rma.index.datagrid.{key}"), &[])
}

fn order_label(key: &str) -> String {
    trans(&format!("admin::app.sales.orders.index.datagrid.{key}"), &[])
}

fn customer_name() -> String {
    concat_name("orders.customer_first_name", "orders.customer_last_name")
}

/// The order statuses with their badge class and label key.
const STATUSES: [(&str, &str, &str); 7] = [
    (Order::STATUS_PROCESSING, "label-processing", "processing"),
    (Order::STATUS_COMPLETED, "label-active", "completed"),
    (Order::STATUS_CANCELED, "label-canceled", "canceled"),
    (Order::STATUS_CLOSED, "label-closed", "closed"),
    (Order::STATUS_PENDING, "label-pending", "pending"),
    (Order::STATUS_PENDING_PAYMENT, "label-pending", "pending-payment"),
    (Order::STATUS_FRAUD, "label-canceled", "fraud"),
];

impl Grid for OrderRMADataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\OrderRMADataGrid"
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
                "orders.base_grand_total",
                "orders.is_guest",
            ])
            .add_select([Expr::from(db::raw!(AssertSqlSafe(customer_name()))).alias("customer_name")])
            .add_select(["order_payment.method_title"])
            .add_select([
                Expr::from(db::raw!("SUM(order_items.qty_ordered)")).alias("total_qty_ordered"),
                Expr::from(db::raw!("COALESCE(SUM(rma_items_agg.total_rma_qty), 0)")).alias("total_rma_qty"),
            ])
            .left_join("order_payment", col("orders.id").eq(col("order_payment.order_id")))
            .left_join("order_items", col("orders.id").eq(col("order_items.order_id")))
            .left_join(rma_items, col("order_items.id").eq(col("rma_items_agg.order_item_id")))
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
                "orders.base_grand_total",
                "orders.is_guest",
                "orders.customer_first_name",
                "orders.customer_last_name",
                "order_payment.method_title",
            ])
            .having(db::raw!(
                "SUM(order_items.qty_ordered) > COALESCE(SUM(rma_items_agg.total_rma_qty), 0)"
            ));

        grid.add_filter("id", "orders.id");
        grid.add_filter("status", "orders.status");
        grid.add_filter("base_grand_total", "orders.base_grand_total");
        grid.add_filter("method_title", "order_payment.method_title");
        grid.add_filter("customer_name", &customer_name());
        grid.add_filter("created_at", "orders.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "increment_id",
                "label": rma_label("order-id"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm text-blue-500\"><a href=\"{}\">#{}</a></span>",
                    display(&row_route("admin.sales.orders.view", row, "increment_id")),
                    display(&row["increment_id"])
                ))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "customer_name",
                "label": rma_label("customer-name"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                let name = display(&row["customer_name"]);

                if truthy(&row["is_guest"]) {
                    return json!(format!("{name} ({})", rma_label("guest")));
                }

                json!(name)
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "created_at",
                "label": rma_label("order-date"),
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

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "base_grand_total",
                "label": rma_label("total"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                let price = core::current().format_base_price(Some(number(&row["base_grand_total"])));

                json!(format!("<span class=\"text-sm\">{}</span>", php::e(&price)))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "method_title",
                "label": order_label("pay-via"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": self.method_options,
            }))
            .closure(|row| {
                json!(format!(
                    "<span class=\"text-sm\">{}{}</span>",
                    trans("admin::app.sales.orders.index.datagrid.pay-by", &[("method", "")]),
                    display(&row["method_title"])
                ))
            }),
        )?;

        let options: Vec<Value> = STATUSES
            .iter()
            .map(|(value, _, key)| json!({ "label": order_label(key), "value": value }))
            .collect();

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": rma_label("status"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": options,
            }))
            .closure(|row| {
                let status = display(&row["status"]);

                STATUSES
                    .iter()
                    .find(|(value, _, _)| *value == status)
                    .map_or(Value::Null, |(_, class, key)| {
                        json!(format!("<p class=\"{class}\">{}</p>", order_label(key)))
                    })
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-view")),
            title: Some(Computed::Value(json!(rma_label("action-view")))),
            method: Some("GET".to_owned()),
            url: Some(Computed::closure(|row| {
                row_route("shop.customers.account.orders.view", row, "id")
            })),
            condition: None,
        });

        Ok(())
    }
}
