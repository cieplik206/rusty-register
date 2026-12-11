//! Port of `Webkul\Admin\DataGrids\Settings\UserDataGrid`.

use std::sync::Arc;

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::models::user::Role;
use crate::support::core::config::{display, is_truthy};
use crate::support::translator::trans;
use crate::support::{acl, storage};
use crate::user::bouncer;

/// The grid with the roles its `RoleRepository` lists, loaded up front since a grid's parts
/// build synchronously.
#[derive(Debug, Default)]
pub struct UserDataGrid {
    roles: Vec<Role>,
}

impl UserDataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        let roles = Role::query().get().await?;

        Ok(DataGrid::new(Self { roles }))
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.settings.users.index.datagrid.{key}"), &[])
}

impl Grid for UserDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\UserDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "user_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("admins")
            .left_join("roles", col("admins.role_id").eq(col("roles.id")))
            .select([
                "admins.id as user_id",
                "admins.name as user_name",
                "admins.image as user_image",
                "admins.status",
                "admins.email",
                "admins.role_id",
                "roles.name as role_name",
            ]);

        grid.add_filter("user_id", "admins.id");
        grid.add_filter("user_name", "admins.name");
        grid.add_filter("role_name", "roles.name");
        grid.add_filter("status", "admins.status");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "user_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "user_name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "user_img",
                "label": label("name"),
                "type": "string",
            }))
            .closure(|row| {
                if is_truthy(&row["user_image"]) {
                    json!(storage::url(&display(&row["user_image"])))
                } else {
                    json!(null)
                }
            }),
        )?;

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

        grid.add_column(ColumnDefinition::new(json!({
            "index": "email",
            "label": label("email"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        let role_options: Vec<_> = self
            .roles
            .iter()
            .map(|role| json!({ "label": role.name, "value": role.name }))
            .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "role_name",
            "label": label("role"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": role_options,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        let signed_in_role = bouncer::signed_in_role();
        let grantable_role_ids: Arc<Vec<String>> = Arc::new(
            self.roles
                .iter()
                .filter(|role| bouncer::can_grant_role(signed_in_role.as_ref(), Some(role)))
                .map(|role| role.id.to_string())
                .collect(),
        );

        for (permission, index, icon, method, route) in [
            (
                "settings.users.edit",
                "edit",
                "icon-edit",
                "GET",
                "admin.settings.users.edit",
            ),
            (
                "settings.users.delete",
                "delete",
                "icon-delete",
                "DELETE",
                "admin.settings.users.delete",
            ),
        ] {
            if !acl::has_permission(permission) {
                continue;
            }

            let mut action = route_action(
                index,
                icon,
                &format!("admin::app.settings.users.index.datagrid.{index}"),
                method,
                route,
                "user_id",
            );
            let grantable_role_ids = Arc::clone(&grantable_role_ids);
            action.condition = Some(Computed::closure(move |row| {
                json!(grantable_role_ids.contains(&display(&row["role_id"])))
            }));
            grid.add_action(action);
        }

        Ok(())
    }
}
