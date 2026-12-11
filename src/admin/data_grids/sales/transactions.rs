//! Port of `Webkul\Admin\DataGrids\Sales\OrderTransactionDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::translator::trans;
use crate::support::{acl, routes};

#[derive(Debug, Default)]
pub struct OrderTransactionDataGrid;

impl OrderTransactionDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.transactions.index.datagrid.{key}"), &[])
}

/// `'<a href="'.route($name, $id).'" ...>#'.$id.'</a>'`.
fn link(route_name: &str, id: &Value) -> Value {
    let id = crate::support::core::config::display(id);
    let url = routes::url(route_name, vec![id.clone().into()]).unwrap_or_default();

    json!(format!(
        "<a href=\"{url}\" class=\"text-blue-600 hover:underline\" target=\"_blank\">#{id}</a>"
    ))
}

impl Grid for OrderTransactionDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\OrderTransactionDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("order_transactions")
            .left_join("orders", col("order_transactions.order_id").eq(col("orders.id")))
            .select([
                "order_transactions.id as id",
                "order_transactions.transaction_id as transaction_id",
                "order_transactions.invoice_id as invoice_id",
                "orders.increment_id as order_id",
                "order_transactions.created_at as created_at",
                "order_transactions.amount as amount",
                "order_transactions.status as status",
            ]);

        grid.add_filter("id", "order_transactions.id");
        grid.add_filter("transaction_id", "order_transactions.transaction_id");
        grid.add_filter("invoice_id", "order_transactions.invoice_id");
        grid.add_filter("order_id", "orders.increment_id");
        grid.add_filter("created_at", "order_transactions.created_at");
        grid.add_filter("status", "order_transactions.status");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "transaction_id",
            "label": label("transaction-id"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "amount",
            "label": label("transaction-amount"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "invoice_id",
                "label": label("invoice-id"),
                "type": "integer",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| link("admin.sales.invoices.view", &row["invoice_id"])),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "order_id",
                "label": label("order-id"),
                "type": "integer",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| link("admin.sales.orders.view", &row["order_id"])),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "status",
            "label": label("status"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("transaction-date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.transactions.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.sales.transactions.index.datagrid.view",
                "GET",
                "admin.sales.transactions.view",
                "id",
            ));
        }

        Ok(())
    }
}
