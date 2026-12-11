//! Port of `Webkul\Admin\DataGrids\Settings\InventorySourcesDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct InventorySourcesDataGrid;

impl InventorySourcesDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.settings.inventory-sources.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for InventorySourcesDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\InventorySourcesDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("inventory_sources").select(["id", "code", "name", "priority", "status"])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        for index in ["code", "name"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(index),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        grid.add_column(ColumnDefinition::new(json!({
            "index": "priority",
            "label": label("priority"),
            "type": "integer",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "boolean",
                "searchable": true,
                "filterable": true,
                "filterable_options": [
                    { "label": label("active"), "value": 1 },
                    { "label": label("inactive"), "value": 0 },
                ],
                "sortable": true,
            }))
            .closure(|row| {
                if is_truthy(&row["status"]) {
                    json!(label("active"))
                } else {
                    json!(label("inactive"))
                }
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.inventory_sources.edit") {
            let mut action = route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.inventory-sources.index.datagrid.edit",
                "GET",
                "admin.settings.inventory_sources.edit",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("settings.inventory_sources.delete") {
            let mut action = route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.inventory-sources.index.datagrid.delete",
                "DELETE",
                "admin.settings.inventory_sources.delete",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        Ok(())
    }
}
