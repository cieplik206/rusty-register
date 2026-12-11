//! Port of `Webkul\Admin\DataGrids\Settings\RolesDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, Computed, DataGrid, Grid, GridState, Row};
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::user::bouncer;

#[derive(Debug, Default)]
pub struct RolesDataGrid;

impl RolesDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.settings.roles.index.datagrid.{key}"), &[])
}

/// `isGrantable($row)`: whether the signed-in admin may grant the role a row lists, and so
/// change it.
fn is_grantable(row: &Row) -> bool {
    let permissions = match &row["permissions"] {
        Value::String(json) => serde_json::from_str(json).unwrap_or(Value::Null),
        other => other.clone(),
    };

    bouncer::can_grant_permissions(
        bouncer::signed_in_role().as_ref(),
        Some(&display(&row["permission_type"])),
        &bouncer::permission_list(Some(&permissions)),
    )
}

impl Grid for RolesDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\RolesDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("roles").select(["id", "name", "permission_type", "permissions"])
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
            "index": "permission_type",
            "label": label("permission-type"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": [
                { "label": label("custom"), "value": "custom" },
                { "label": label("all"), "value": "all" },
            ],
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        for (permission, index, icon, method, route) in [
            (
                "settings.roles.edit",
                "edit",
                "icon-edit",
                "GET",
                "admin.settings.roles.edit",
            ),
            (
                "settings.roles.delete",
                "delete",
                "icon-delete",
                "DELETE",
                "admin.settings.roles.delete",
            ),
        ] {
            if !acl::has_permission(permission) {
                continue;
            }

            let mut action = route_action(
                index,
                icon,
                &format!("admin::app.settings.roles.index.datagrid.{index}"),
                method,
                route,
                "id",
            );
            action.index = None;
            action.condition = Some(Computed::closure(|row| json!(is_grantable(row))));
            grid.add_action(action);
        }

        Ok(())
    }
}
