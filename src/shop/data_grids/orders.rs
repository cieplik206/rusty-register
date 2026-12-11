//! Port of `Webkul\Shop\DataGrids\OrderDataGrid`: the signed-in customer's orders.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::models::sales::Order;
use crate::support::core::{self, config::display};
use crate::support::routes;
use crate::support::translator::trans;

#[derive(Debug)]
pub struct OrderDataGrid {
    /// `auth()->guard('customer')->user()->id`.
    pub customer_id: u32,
}

impl OrderDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn label(key: &str) -> String {
    trans(&format!("shop::app.customers.account.orders.{key}"), &[])
}

/// A decimal column's value as PHP casts it to a float.
pub fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        _ => 0.0,
    }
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
        label(&format!("status.options.{key}"))
    ))
}

impl Grid for OrderDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Shop\\DataGrids\\OrderDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("orders")
            .select([
                "orders.id",
                "orders.increment_id",
                "orders.status",
                "orders.created_at",
                "orders.grand_total",
                "orders.order_currency_code",
            ])
            .filter(db::col("customer_id").eq(self.customer_id))
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("order-date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "grand_total",
                "label": label("total"),
                "type": "decimal",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| {
                let currency = display(&row["order_currency_code"]);

                json!(core::current().format_price(Some(number(&row["grand_total"])), Some(&currency)))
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
        .map(|(value, key)| json!({ "label": label(&format!("status.options.{key}")), "value": value }))
        .collect();

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status.title"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": options,
                "sortable": true,
            }))
            .closure(|row| status_label(&display(&row["status"]))),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-eye")),
            title: Some(Computed::Value(json!(label("action-view")))),
            method: Some("GET".to_owned()),
            url: Some(Computed::closure(|row| {
                json!(
                    routes::url("shop.customers.account.orders.view", vec![display(&row["id"]).into()])
                        .unwrap_or_default()
                )
            })),
            condition: None,
        });

        Ok(())
    }
}
