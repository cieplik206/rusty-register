//! Port of `Webkul\Admin\DataGrids\Sales\BookingDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::core::config::display;
use crate::support::php;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct BookingDataGrid;

impl BookingDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.booking.index.datagrid.{key}"), &[])
}

/// `Carbon::createFromTimestamp($seconds)->timezone(config('app.timezone'))->format($format)`.
pub fn unix_date(seconds: &Value, format: &str) -> Value {
    display(seconds)
        .parse::<i64>()
        .ok()
        .and_then(|seconds| laravel::time::Timestamp::from_second(seconds).ok())
        .and_then(|timestamp| timestamp.in_tz(&php::timezone()).ok())
        .map_or(Value::Null, |time| json!(php::date(format, &time)))
}

impl Grid for BookingDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\BookingDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("bookings")
            .left_join("orders", col("bookings.order_id").eq(col("orders.id")))
            .select([
                "orders.increment_id as order_id",
                "orders.created_at as created_at",
                "bookings.id as id",
                "bookings.from as from",
                "bookings.to as to",
                "bookings.qty as qty",
            ]);

        grid.add_filter("id", "bookings.id");
        grid.add_filter("order_id", "orders.increment_id");
        grid.add_filter("qty", "bookings.qty");
        grid.add_filter("from", "(to_timestamp(bookings.\"from\") AT TIME ZONE 'UTC')");
        grid.add_filter("to", "(to_timestamp(bookings.\"to\") AT TIME ZONE 'UTC')");
        grid.add_filter("created_at", "orders.created_at");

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

        grid.add_column(ColumnDefinition::new(json!({
            "index": "order_id",
            "label": label("order-id"),
            "type": "integer",
            "searchable": true,
            "sortable": true,
            "filterable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "qty",
            "label": label("qty"),
            "type": "integer",
            "searchable": true,
            "sortable": true,
            "filterable": true,
        })))?;

        for index in ["from", "to"] {
            grid.add_column(
                ColumnDefinition::new(json!({
                    "index": index,
                    "label": label(index),
                    "type": "datetime",
                    "searchable": true,
                    "sortable": true,
                    "filterable": true,
                    "filterable_type": "datetime_range",
                }))
                .closure(move |row| unix_date(&row[index], "d M, Y H:iA")),
            )?;
        }

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("created-date"),
            "type": "datetime",
            "searchable": true,
            "sortable": true,
            "filterable": true,
            "filterable_type": "datetime_range",
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(route_action(
            "",
            "icon-view",
            "admin::app.sales.booking.index.datagrid.view",
            "GET",
            "admin.sales.orders.view",
            "order_id",
        ));

        Ok(())
    }
}
