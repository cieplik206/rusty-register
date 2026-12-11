//! Port of `Webkul\Shop\DataGrids\GDPRRequestsDatagrid`: the signed-in customer's data requests.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// `GDPRRequestsDatagrid::STATUS_COMPLETED`.
pub const STATUS_COMPLETED: &str = "completed";
/// `GDPRRequestsDatagrid::STATUS_PENDING`.
pub const STATUS_PENDING: &str = "pending";
/// `GDPRRequestsDatagrid::STATUS_DECLINED`.
pub const STATUS_DECLINED: &str = "declined";
/// `GDPRRequestsDatagrid::STATUS_PROCESSING`.
pub const STATUS_PROCESSING: &str = "processing";
/// `GDPRRequestsDatagrid::STATUS_REVOKED`.
pub const STATUS_REVOKED: &str = "revoked";

#[derive(Debug)]
pub struct GDPRRequestsDataGrid {
    /// `auth()->guard('customer')->user()->id`.
    pub customer_id: u32,
}

impl GDPRRequestsDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn label(key: &str) -> String {
    trans(&format!("shop::app.customers.account.gdpr.index.datagrid.{key}"), &[])
}

fn status_label(status: &str) -> Value {
    match status {
        STATUS_COMPLETED => json!(format!("<p class=\"label-active\">{}</p>", label("completed"))),
        STATUS_PENDING => json!(format!("<p class=\"label-pending\">{}</p>", label("pending"))),
        STATUS_DECLINED => json!(format!("<p class=\"label-canceled\">{}</p>", label("declined"))),
        STATUS_PROCESSING => json!(format!("<p class=\"label-processing\">{}</p>", label("processing"))),
        STATUS_REVOKED => json!(format!("<span class=\"label-closed\">{}</span>", label("revoked"))),
        _ => Value::Null,
    }
}

/// The revoke button: a form posting to the revoke route while the request is pending, else a
/// disabled button. Bagisto reads the status the status column's closure kept for the row.
fn revoke_button(row: &crate::data_grid::Row) -> Value {
    let button = label("revoke-btn");

    if display(&row["status"]) != STATUS_PENDING {
        return json!(format!(
            "<button class=\"primary-button rounded-full px-6 py-1.5 max-sm:py-1\" disabled>{button}</button>"
        ));
    }

    let url = routes::url("shop.customers.account.gdpr.revoke", vec![display(&row["id"]).into()]).unwrap_or_default();
    let token = laravel::session::csrf_token().unwrap_or_default();

    json!(format!(
        "<form method=\"POST\" action=\"{url}\" style=\"display:inline;\"><input type=\"hidden\" name=\"_token\" value=\"{token}\" autocomplete=\"off\"><button type=\"submit\" class=\"primary-button rounded-full px-6 py-1.5 max-sm:py-1\">{button}</button></form>"
    ))
}

impl Grid for GDPRRequestsDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Shop\\DataGrids\\GDPRRequestsDatagrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("gdpr_data_request as gdpr")
            .select([
                "gdpr.id",
                "gdpr.status",
                "gdpr.type",
                "gdpr.message",
                "gdpr.created_at",
                "gdpr.updated_at",
            ])
            .filter(col("gdpr.customer_id").eq(self.customer_id))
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
                    { "label": label("update"), "value": "update" },
                ],
            }))
            .closure(|row| match display(&row["type"]).as_str() {
                "delete" => json!(label("delete")),
                "update" => json!(label("update")),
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
            "label": label("date"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "revoke",
                "label": label("revoke-btn"),
                "type": "string",
                "sortable": false,
                "searchable": false,
                "filterable": false,
            }))
            .closure(revoke_button),
        )?;

        Ok(())
    }
}
