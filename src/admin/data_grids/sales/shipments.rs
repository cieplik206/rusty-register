//! Port of `Webkul\Admin\DataGrids\Sales\OrderShipmentDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::sales::OrderAddress;
use crate::support::acl;
use crate::support::translator::trans;

const INVENTORY_SOURCE_NAME: &str = "CASE WHEN shipments.inventory_source_id IS NOT NULL THEN inventory_sources.name ELSE shipments.inventory_source_name END";
const SHIPPED_TO: &str = "CONCAT(order_address_shipping.first_name, ' ', order_address_shipping.last_name)";

#[derive(Debug, Default)]
pub struct OrderShipmentDataGrid;

impl OrderShipmentDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.shipments.index.datagrid.{key}"), &[])
}

impl Grid for OrderShipmentDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\OrderShipmentDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("shipments")
            .left_join(
                "addresses as order_address_shipping",
                col("order_address_shipping.order_id").eq(col("shipments.order_id"))
                    & col("order_address_shipping.address_type").eq(OrderAddress::ADDRESS_TYPE_SHIPPING),
            )
            .left_join("orders", col("shipments.order_id").eq(col("orders.id")))
            .left_join(
                "inventory_sources",
                col("shipments.inventory_source_id").eq(col("inventory_sources.id")),
            )
            .select([
                "shipments.id as shipment_id",
                "orders.increment_id as shipment_order_id",
                "shipments.total_qty as shipment_total_qty",
                "orders.created_at as order_date",
                "shipments.created_at as shipment_created_at",
            ])
            .add_select([
                db::raw!(
                    "CONCAT(order_address_shipping.first_name, ' ', order_address_shipping.last_name) as shipped_to"
                ),
                db::raw!(
                    "CASE WHEN shipments.inventory_source_id IS NOT NULL THEN inventory_sources.name ELSE shipments.inventory_source_name END as inventory_source_name"
                ),
            ]);

        grid.add_filter("shipment_id", "shipments.id");
        grid.add_filter("shipment_order_id", "orders.increment_id");
        grid.add_filter("shipment_total_qty", "shipments.total_qty");
        grid.add_filter("inventory_source_name", INVENTORY_SOURCE_NAME);
        grid.add_filter("order_date", "orders.created_at");
        grid.add_filter("shipment_created_at", "shipments.created_at");
        grid.add_filter("shipped_to", SHIPPED_TO);

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "shipment_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "shipment_order_id",
            "label": label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "shipment_total_qty",
            "label": label("total-qty"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "inventory_source_name",
            "label": label("inventory-source"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "shipped_to",
            "label": label("shipment-to"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "order_date",
            "label": label("order-date"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "shipment_created_at",
            "label": label("shipment-date"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.shipments.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.sales.shipments.index.datagrid.view",
                "GET",
                "admin.sales.shipments.view",
                "shipment_id",
            ));
        }

        Ok(())
    }
}
