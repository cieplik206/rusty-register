//! Port of `Webkul\Admin\DataGrids\Sales\RMA\RMADataGrid`: every return request.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Expr, col};
use serde_json::{Value, json};

use super::{concat_name, id_action, row_route, truthy};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::rma::RMAStatus;
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::php;
use crate::support::translator::trans;

const LABELS: &str = "admin::app.sales.rma.all-rma.index.datagrid";

#[derive(Debug)]
pub struct RMADataGrid {
    /// `$this->rmaStatusRepository->all(['title as label', 'title as value'])`.
    status_options: Vec<Value>,
}

impl RMADataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        let status_options = RMAStatus::query()
            .get()
            .await?
            .into_iter()
            .map(|status| json!({ "label": status.title, "value": status.title }))
            .collect();

        Ok(DataGrid::new(Self { status_options }))
    }
}

fn label(key: &str) -> String {
    trans(&format!("{LABELS}.{key}"), &[])
}

fn customer_name() -> String {
    concat_name("orders.customer_first_name", "orders.customer_last_name")
}

impl Grid for RMADataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\RMADataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("rma")
            .left_join("orders", col("orders.id").eq(col("rma.order_id")))
            .left_join("rma_statuses", col("rma_statuses.id").eq(col("rma.rma_status_id")))
            .select(["rma.id", "rma.order_id", "orders.is_guest as is_guest"])
            .add_select([Expr::from(db::raw!(AssertSqlSafe(customer_name()))).alias("customer_name")])
            .add_select([
                "rma_statuses.title",
                "rma.created_at",
                "orders.status as order_status",
                "rma_statuses.color as rma_status_color",
            ])
            .filter(db::raw!("rma.order_id IN (SELECT id FROM orders)"));

        grid.add_filter("id", "rma.id");
        grid.add_filter("order_id", "rma.order_id");
        grid.add_filter("title", "rma_statuses.title");
        grid.add_filter("created_at", "rma.created_at");
        grid.add_filter("customer_name", &customer_name());

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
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
                "type": "integer",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                json!(format!(
                    "<a href=\"{}\"><span class='text-blue-600'>#{}</span></a>",
                    display(&row_route("admin.sales.orders.view", row, "order_id")),
                    display(&row["order_id"])
                ))
            }),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "customer_name",
                "label": label("customer-name"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            }))
            .closure(|row| {
                let name = php::e(&display(&row["customer_name"]));

                if truthy(&row["is_guest"]) {
                    return json!(format!("<span>{name} ({})</span>", label("guest")));
                }

                json!(name)
            }),
        )?;

        // Bagisto's `order_status == canceled && order_status == closed` branch can never hold, so
        // every row shows its status in the status's own color.
        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "title",
                "label": label("rma-status"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_type": "dropdown",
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
        if acl::has_permission("sales.rma.requests") {
            grid.add_action(id_action(
                "icon-view",
                &format!("{LABELS}.view"),
                "GET",
                "admin.sales.rma.requests.view",
            ));
        }

        Ok(())
    }
}
