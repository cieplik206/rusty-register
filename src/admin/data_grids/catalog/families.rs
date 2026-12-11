//! Port of `Webkul\Admin\DataGrids\Catalog\AttributeFamilyDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct AttributeFamilyDataGrid;

impl AttributeFamilyDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.catalog.families.index.datagrid.{key}"), &[])
}

impl Grid for AttributeFamilyDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Catalog\\AttributeFamilyDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("attribute_families").select(["id", "code", "name"])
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

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        for (permission, icon, key, method, route) in [
            (
                "catalog.families.edit",
                "icon-edit",
                "edit",
                "GET",
                "admin.catalog.families.edit",
            ),
            (
                "catalog.families.delete",
                "icon-delete",
                "delete",
                "DELETE",
                "admin.catalog.families.delete",
            ),
        ] {
            if acl::has_permission(permission) {
                let mut action = route_action(
                    "",
                    icon,
                    &format!("admin::app.catalog.families.index.datagrid.{key}"),
                    method,
                    route,
                    "id",
                );
                action.index = None;
                grid.add_action(action);
            }
        }

        Ok(())
    }
}
