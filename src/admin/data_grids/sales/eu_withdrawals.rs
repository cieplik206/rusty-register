//! Port of `Webkul\Admin\DataGrids\Sales\EUWithdrawalDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::eu_withdrawal::WithdrawalStatus;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{acl, core, php, routes};

#[derive(Debug, Default)]
pub struct EUWithdrawalDataGrid;

impl EUWithdrawalDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.eu-withdrawal.datagrid.{key}"), &[])
}

/// `Carbon::parse($value)->format('d M Y, H:i T')`, empty for no value.
fn date_time(value: &Value) -> Value {
    let text = display(value);

    if text.is_empty() {
        return json!("");
    }

    json!(php::parse_date(&text).map_or_else(String::new, |date| php::date("d M Y, H:i T", &date)))
}

impl Grid for EUWithdrawalDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\EUWithdrawalDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("eu_withdrawals as w")
            .left_join("orders as o", col("w.order_id").eq(col("o.id")))
            .left_join("channels as c", col("w.channel_id").eq(col("c.id")))
            .select([
                "w.id",
                "w.uuid",
                "w.order_id",
                "w.customer_email",
                "w.status",
                "w.received_at",
                "w.confirmation_sent_at",
                "w.confirmation_error",
                "o.increment_id as order_increment_id",
                "c.code as channel_code",
            ]);

        grid.add_filter("uuid", "w.uuid");
        grid.add_filter("customer_email", "w.customer_email");
        grid.add_filter("status", "w.status");
        grid.add_filter("received_at", "w.received_at");
        grid.add_filter("confirmation_sent_at", "w.confirmation_sent_at");
        grid.add_filter("order_increment_id", "o.increment_id");
        grid.add_filter("channel_code", "c.code");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "received_at",
                "label": label("received-at"),
                "type": "datetime",
                "filterable": true,
                "filterable_type": "datetime_range",
                "sortable": true,
            }))
            .closure(|row| date_time(&row["received_at"])),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "order_increment_id",
                "label": label("order"),
                "type": "string",
                "searchable": true,
                "filterable": true,
            }))
            .closure(|row| {
                let url =
                    routes::url("admin.sales.orders.view", vec![display(&row["order_id"]).into()]).unwrap_or_default();
                let number = match &row["order_increment_id"] {
                    Value::Null => display(&row["order_id"]),
                    increment_id => display(increment_id),
                };

                json!(format!(
                    "<a href=\"{url}\" class=\"text-blue-600 hover:underline dark:text-blue-400\">#{}</a>",
                    php::e(&number)
                ))
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_email",
            "label": label("customer-email"),
            "type": "string",
            "searchable": true,
            "filterable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": trans("admin::app.eu-withdrawal.status.received", &[]), "value": WithdrawalStatus::RECEIVED },
                    { "label": trans("admin::app.eu-withdrawal.status.refunded", &[]), "value": WithdrawalStatus::REFUNDED },
                    { "label": trans("admin::app.eu-withdrawal.status.declined", &[]), "value": WithdrawalStatus::DECLINED },
                ],
                "sortable": true,
            }))
            .closure(|row| {
                let status = display(&row["status"]);
                let text = php::e(&trans(&format!("admin::app.eu-withdrawal.status.{status}"), &[]));

                let class = match status.as_str() {
                    "refunded" => "label-active",
                    "declined" => "label-canceled",
                    _ => "label-pending",
                };

                json!(format!("<p class=\"{class}\">{text}</p>"))
            }),
        )?;

        let core = core::current();
        let channels: Vec<Value> = core
            .all_channels()
            .iter()
            .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.code }))
            .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "channel_code",
            "label": label("channel"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": channels,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "confirmation_sent_at",
                "label": label("confirmation-sent-at"),
                "type": "datetime",
                "filterable": true,
                "filterable_type": "datetime_range",
                "sortable": true,
            }))
            .closure(|row| date_time(&row["confirmation_sent_at"])),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "uuid",
            "label": label("uuid"),
            "type": "string",
            "searchable": true,
            "filterable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.eu_withdrawals.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.eu-withdrawal.datagrid.view",
                "GET",
                "admin.sales.eu_withdrawals.view",
                "id",
            ));
        }

        Ok(())
    }
}
