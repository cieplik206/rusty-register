//! Port of `Webkul\Admin\DataGrids\Customers\GDPRDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::translator::trans;

pub const STATUS_PENDING: &str = "pending";
pub const STATUS_PROCESSING: &str = "processing";
pub const STATUS_COMPLETED: &str = "completed";
pub const STATUS_DECLINED: &str = "declined";
pub const STATUS_REVOKED: &str = "revoked";

const CUSTOMER_NAME: &str = "CONCAT(customers.first_name, ' ', customers.last_name)";

#[derive(Debug, Default)]
pub struct GDPRDataGrid;

impl GDPRDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.customers.gdpr.index.datagrid.{key}"), &[])
}

fn status_label(status: &str) -> Value {
    let (class, key) = match status {
        STATUS_COMPLETED => ("label-active", "completed"),
        STATUS_PENDING => ("label-pending", "pending"),
        STATUS_DECLINED => ("label-canceled", "declined"),
        STATUS_PROCESSING => ("label-processing", "processing"),
        STATUS_REVOKED => ("label-closed", "revoked"),
        _ => return Value::Null,
    };

    json!(format!("<p class=\"{class}\">{}</p>", label(key)))
}

impl Grid for GDPRDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\GDPRDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("gdpr_data_request as gdpr")
            .left_join("customers", col("gdpr.customer_id").eq(col("customers.id")))
            .select([
                "gdpr.id",
                "gdpr.customer_id",
                "gdpr.status",
                "gdpr.type",
                "gdpr.message",
                "gdpr.created_at",
            ])
            .add_select([db::raw!(
                "CONCAT(customers.first_name, ' ', customers.last_name) as customer_name"
            )]);

        grid.add_filter("id", "gdpr.id");
        grid.add_filter("type", "gdpr.type");
        grid.add_filter("created_at", "gdpr.created_at");
        grid.add_filter("status", "gdpr.status");
        grid.add_filter("customer_name", CUSTOMER_NAME);

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "searchable": true,
            "sortable": true,
            "filterable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_name",
            "label": label("customer-name"),
            "type": "string",
            "searchable": true,
            "sortable": true,
            "filterable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "string",
                "searchable": true,
                "sortable": false,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("pending"), "value": STATUS_PENDING },
                    { "label": label("processing"), "value": STATUS_PROCESSING },
                    { "label": label("completed"), "value": STATUS_COMPLETED },
                    { "label": label("declined"), "value": STATUS_DECLINED },
                    { "label": label("revoked"), "value": STATUS_REVOKED },
                ],
            }))
            .closure(|row| status_label(&display(&row["status"]))),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "type",
                "label": label("type"),
                "type": "string",
                "sortable": false,
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("delete"), "value": "delete" },
                    { "label": label("edit"), "value": "update" },
                ],
            }))
            .closure(|row| match display(&row["type"]).as_str() {
                "delete" => json!(label("delete")),
                "update" => json!(label("edit")),
                _ => Value::Null,
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "message",
            "label": label("message"),
            "type": "string",
            "sortable": false,
            "searchable": true,
            "filterable": false,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("created-at"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("customers.gdpr_requests.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.customers.gdpr.index.datagrid.edit",
                "GET",
                "admin.customers.gdpr.edit",
                "id",
            ));
        }

        if acl::has_permission("customers.gdpr_requests.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.customers.gdpr.index.datagrid.delete",
                "DELETE",
                "admin.customers.gdpr.delete",
                "id",
            ));
        }

        Ok(())
    }
}
