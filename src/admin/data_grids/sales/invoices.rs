//! Port of `Webkul\Admin\DataGrids\Sales\OrderInvoiceDataGrid`.

use laravel::db::{self, Builder, col};
use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState, MassActionDefinition, Row};
use crate::models::sales::Invoice;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{acl, core, php, routes};

#[derive(Debug, Default)]
pub struct OrderInvoiceDataGrid;

impl OrderInvoiceDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.invoices.index.datagrid.{key}"), &[])
}

fn count(key: &str, count: i64) -> String {
    trans(
        &format!("admin::app.sales.invoices.index.datagrid.{key}"),
        &[("count", &count.to_string())],
    )
}

/// `(int) $from->diffInDays($to, false)`: the whole days from one moment to the other, negative
/// when the second is earlier.
fn days_between(from: Timestamp, to: Timestamp) -> i64 {
    to.duration_since(from).as_secs() / 86_400
}

/// The row's `created_at` in the app's timezone, as a moment.
fn created_at(row: &Row) -> Option<Timestamp> {
    let created_at = display(&row["created_at"]);
    let datetime = DateTime::strptime("%Y-%m-%d %H:%M:%S", created_at.get(..19)?).ok()?;

    datetime.in_tz(&php::timezone()).ok().map(|zoned| zoned.timestamp())
}

/// The `state` column: paid, pending with the days left to pay (or overdue by), or overdue with
/// the days since it was due.
fn state_label(row: &Row) -> Value {
    let due_duration = core::current()
        .config_data("sales.invoice_settings.payment_terms.due_duration")
        .as_f64()
        .or_else(|| {
            display(&core::current().config_data("sales.invoice_settings.payment_terms.due_duration"))
                .parse()
                .ok()
        })
        .unwrap_or_default() as i64;

    let today = laravel::now().timestamp();
    let due_date = created_at(row).map(|created_at| {
        created_at
            .checked_add(laravel::time::SignedDuration::from_hours(24 * due_duration))
            .unwrap_or(created_at)
    });

    let state = display(&row["state"]);

    if state == Invoice::STATUS_PAID {
        return json!(format!("<p class=\"label-active\">{}</p>", label("paid")));
    }

    if state == Invoice::STATUS_PENDING || state == Invoice::STATUS_PENDING_PAYMENT {
        let days_left = due_date.map_or(0, |due_date| days_between(today, due_date));

        let extra = if days_left >= 0 {
            count("days-left", days_left)
        } else {
            count("overdue-by", days_left.abs())
        };

        return json!(format!(
            "<div class=\"flex flex-col gap-1\"><p class=\"label-pending\">{}</p><p class=\"block text-xs italic leading-5 text-red-600 dark:text-gray-300\">{extra}</p></div>",
            label("pending")
        ));
    }

    if state == Invoice::STATUS_OVERDUE {
        let days_overdue = due_date.map_or(0, |due_date| days_between(due_date, today));

        let extra = if days_overdue >= 0 {
            count("days-overdue", days_overdue)
        } else {
            String::new()
        };

        return json!(format!(
            "<div class=\"flex flex-col gap-1\"><p class=\"label-canceled\">{}</p><p class=\"block text-xs italic leading-5 text-red-600 dark:text-gray-300\">{extra}</p></div>",
            label("overdue")
        ));
    }

    row["state"].clone()
}

impl Grid for OrderInvoiceDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\OrderInvoiceDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("invoices")
            .left_join("orders", col("invoices.order_id").eq(col("orders.id")))
            .select([
                "invoices.id as id",
                "orders.increment_id as order_id",
                "invoices.state as state",
                "invoices.base_grand_total as base_grand_total",
                "invoices.created_at as created_at",
            ])
            .add_select([db::raw!(
                "CASE WHEN invoices.increment_id IS NOT NULL THEN invoices.increment_id ELSE CAST(invoices.id AS CHAR) END AS increment_id"
            )]);

        grid.add_filter("increment_id", "invoices.increment_id");
        grid.add_filter("order_id", "orders.increment_id");
        grid.add_filter("base_grand_total", "invoices.base_grand_total");
        grid.add_filter("created_at", "invoices.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": label("id"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "order_id",
            "label": label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "base_grand_total",
                "label": label("grand-total"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| {
                let total = display(&row["base_grand_total"]).parse::<f64>().ok();

                json!(core::current().format_base_price(total))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "state",
                "label": label("status"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(state_label),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("invoice-date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.invoices.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.sales.invoices.index.datagrid.view",
                "GET",
                "admin.sales.invoices.view",
                "id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if !acl::has_permission("sales.invoices.update") {
            return Ok(());
        }

        grid.add_mass_action(MassActionDefinition {
            icon: None,
            title: Some(label("update-status")),
            method: Some("POST".to_owned()),
            url: Some(json!(
                routes::url("admin.sales.invoices.mass_update.state", vec![]).unwrap_or_default()
            )),
            options: Some(vec![
                json!({ "label": label("pending"), "value": Invoice::STATUS_PENDING }),
                json!({ "label": label("paid"), "value": Invoice::STATUS_PAID }),
                json!({ "label": label("overdue"), "value": Invoice::STATUS_OVERDUE }),
            ]),
        });

        Ok(())
    }
}
