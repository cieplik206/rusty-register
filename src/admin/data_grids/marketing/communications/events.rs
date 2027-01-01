//! Port of `Webkul\Admin\DataGrids\Marketing\Communications\EventDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct EventDataGrid;

impl EventDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.communications.events.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for EventDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Communications\\EventDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("marketing_events").select(["id", "name", "date"])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "date",
            "label": label("date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "local_time": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.communications.events.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.communications.events.index.datagrid.edit",
                "PUT",
                "admin.marketing.communications.events.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.communications.events.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.communications.events.index.datagrid.delete",
                "DELETE",
                "admin.marketing.communications.events.delete",
                "id",
            ));
        }

        Ok(())
    }
}
