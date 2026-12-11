//! Port of `Webkul\Shop\DataGrids\DownloadableProductDataGrid`: the links the signed-in customer
//! bought.

use laravel::db::{self, Builder, Expr, col};
use serde_json::{Value, json};

use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::core::config::display;
use crate::support::php::e;
use crate::support::routes;
use crate::support::translator::trans;

/// `DownloadableProductDataGrid::STATUS_EXPIRED`.
pub const STATUS_EXPIRED: &str = "expired";
/// `DownloadableProductDataGrid::STATUS_PENDING`.
pub const STATUS_PENDING: &str = "pending";
/// `DownloadableProductDataGrid::STATUS_AVAILABLE`.
pub const STATUS_AVAILABLE: &str = "available";

#[derive(Debug)]
pub struct DownloadableProductDataGrid {
    /// `auth()->guard('customer')->user()->id`.
    pub customer_id: u32,
}

impl DownloadableProductDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn label(key: &str) -> String {
    trans(&format!("shop::app.customers.account.downloadable-products.{key}"), &[])
}

/// The product name, linked to its download once the link is available and its invoice paid.
fn product_name(row: &crate::data_grid::Row) -> Value {
    let status = display(&row["status"]);
    let name = e(&display(&row["product_name"]));

    if status == STATUS_PENDING || status == STATUS_EXPIRED || display(&row["invoice_state"]) != "paid" {
        return json!(name);
    }

    let url = routes::url(
        "shop.customers.account.downloadable_products.download",
        vec![display(&row["id"]).into()],
    )
    .unwrap_or_default();

    json!(format!(
        "<a class=\"text-blue-600\" href=\"{url}\" target=\"_blank\">{name}</a>"
    ))
}

fn status_label(status: &str) -> Value {
    let class = match status {
        STATUS_EXPIRED => "label-closed",
        STATUS_PENDING => "label-pending",
        STATUS_AVAILABLE => "label-active",
        _ => return Value::Null,
    };

    json!(format!("<p class=\"{class}\">{}</p>", label(status)))
}

/// `! $row->download_bought`: none bought means unlimited.
fn is_unlimited(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(bought) => !bought,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty() || text == "0",
        _ => false,
    }
}

impl Grid for DownloadableProductDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Shop\\DataGrids\\DownloadableProductDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let remaining_downloads = Expr::from(db::raw!(
            "(downloadable_link_purchased.download_bought - downloadable_link_purchased.download_canceled - downloadable_link_purchased.download_used)"
        ))
        .alias("remaining_downloads");

        let query = db::table("downloadable_link_purchased")
            .distinct()
            .left_join(
                "orders",
                col("downloadable_link_purchased.order_id").eq(col("orders.id")),
            )
            .left_join(
                "invoices",
                col("downloadable_link_purchased.order_id").eq(col("invoices.order_id")),
            )
            .select([
                "downloadable_link_purchased.*",
                "invoices.state as invoice_state",
                "orders.increment_id",
            ])
            .add_select([remaining_downloads])
            .filter(col("downloadable_link_purchased.customer_id").eq(self.customer_id));

        grid.add_filter("status", "downloadable_link_purchased.status");
        grid.add_filter("created_at", "downloadable_link_purchased.created_at");
        grid.add_filter("increment_id", "orders.increment_id");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": label("orderId"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "product_name",
                "label": label("title"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(product_name),
        )?;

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
                "index": "status",
                "label": label("status"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("expired"), "value": STATUS_EXPIRED },
                    { "label": label("pending"), "value": STATUS_PENDING },
                    { "label": label("available"), "value": STATUS_AVAILABLE },
                ],
                "sortable": true,
            }))
            .closure(|row| status_label(&display(&row["status"]))),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "remaining_downloads",
                "label": label("remaining-downloads"),
                "type": "integer",
                "sortable": true,
            }))
            .closure(|row| {
                if is_unlimited(&row["download_bought"]) {
                    return json!(label("unlimited"));
                }

                row["remaining_downloads"].clone()
            }),
        )?;

        Ok(())
    }
}
