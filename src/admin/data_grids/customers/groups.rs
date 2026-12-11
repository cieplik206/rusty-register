//! Port of `Webkul\Admin\DataGrids\Customers\GroupDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct GroupDataGrid;

impl GroupDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.customers.groups.index.datagrid.{key}"), &[])
}

impl Grid for GroupDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\GroupDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("customer_groups").select(["id", "code", "name"])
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
            "index": "code",
            "label": label("code"),
            "type": "string",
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

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("customers.groups.edit") {
            grid.add_action(ActionDefinition {
                index: Some("edit".to_owned()),
                icon: Some(json!("icon-edit")),
                title: Some(Computed::Value(json!(label("edit")))),
                method: Some("PUT".to_owned()),
                url: Some(Computed::closure(|_| json!(""))),
                condition: None,
            });
        }

        if acl::has_permission("customers.groups.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.customers.groups.index.datagrid.delete",
                "DELETE",
                "admin.customers.groups.delete",
                "id",
            ));
        }

        Ok(())
    }
}
