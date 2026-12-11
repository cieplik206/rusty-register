//! Port of `Webkul\Admin\DataGrids\Sales\OrderRefundDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::sales::OrderAddress;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{acl, core};

const BILLED_TO: &str = "CONCAT(order_address_billing.first_name, ' ', order_address_billing.last_name)";

#[derive(Debug, Default)]
pub struct OrderRefundDataGrid;

impl OrderRefundDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.refunds.index.datagrid.{key}"), &[])
}

impl Grid for OrderRefundDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\OrderRefundDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("refunds")
            .left_join("orders", col("refunds.order_id").eq(col("orders.id")))
            .left_join(
                "addresses as order_address_billing",
                col("order_address_billing.order_id").eq(col("orders.id"))
                    & col("order_address_billing.address_type").eq(OrderAddress::ADDRESS_TYPE_BILLING),
            )
            .select([
                "refunds.id",
                "orders.increment_id",
                "refunds.state",
                "refunds.base_grand_total",
                "refunds.created_at",
            ])
            .add_select([db::raw!(
                "CONCAT(order_address_billing.first_name, ' ', order_address_billing.last_name) as billed_to"
            )]);

        grid.add_filter("billed_to", BILLED_TO);
        grid.add_filter("id", "refunds.id");
        grid.add_filter("increment_id", "orders.increment_id");
        grid.add_filter("state", "refunds.state");
        grid.add_filter("base_grand_total", "refunds.base_grand_total");
        grid.add_filter("created_at", "refunds.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "base_grand_total",
                "label": label("refunded-amount"),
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

        grid.add_column(ColumnDefinition::new(json!({
            "index": "billed_to",
            "label": label("billed-to"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("refund-date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.refunds.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.sales.refunds.index.datagrid.view",
                "GET",
                "admin.sales.refunds.view",
                "id",
            ));
        }

        Ok(())
    }
}
