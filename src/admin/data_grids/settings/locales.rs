//! Port of `Webkul\Admin\DataGrids\Settings\LocalesDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct LocalesDataGrid;

impl LocalesDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

impl Grid for LocalesDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\LocalesDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("locales").select(("id", "code", "name", "direction"))
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": trans("admin::app.settings.locales.index.datagrid.id", &[]),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "code",
            "label": trans("admin::app.settings.locales.index.datagrid.code", &[]),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": trans("admin::app.settings.locales.index.datagrid.name", &[]),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "direction",
                "label": trans("admin::app.settings.locales.index.datagrid.direction", &[]),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": trans("admin::app.settings.locales.index.datagrid.ltr", &[]), "value": "ltr" },
                    { "label": trans("admin::app.settings.locales.index.datagrid.rtl", &[]), "value": "rtl" },
                ],
                "sortable": true,
            }))
            .closure(|row| {
                if row["direction"] == json!("ltr") {
                    return json!(trans("admin::app.settings.locales.index.datagrid.ltr", &[]));
                }

                json!(trans("admin::app.settings.locales.index.datagrid.rtl", &[]))
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.locales.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.locales.index.datagrid.edit",
                "GET",
                "admin.settings.locales.edit",
                "id",
            ));
        }

        if acl::has_permission("settings.locales.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.locales.index.datagrid.delete",
                "DELETE",
                "admin.settings.locales.delete",
                "id",
            ));
        }

        Ok(())
    }
}
