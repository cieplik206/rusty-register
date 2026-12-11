//! Port of `Webkul\Admin\DataGrids\Settings\CurrencyDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct CurrencyDataGrid;

impl CurrencyDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

impl Grid for CurrencyDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\CurrencyDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("currencies").select(("id", "name", "code"))
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": trans("admin::app.settings.currencies.index.datagrid.id", &[]),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        for index in ["name", "code"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": trans(&format!("admin::app.settings.currencies.index.datagrid.{index}"), &[]),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.currencies.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.currencies.index.datagrid.edit",
                "GET",
                "admin.settings.currencies.edit",
                "id",
            ));
        }

        if acl::has_permission("settings.currencies.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.currencies.index.datagrid.delete",
                "DELETE",
                "admin.settings.currencies.delete",
                "id",
            ));
        }

        Ok(())
    }
}
