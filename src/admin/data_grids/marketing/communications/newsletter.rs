//! Port of `Webkul\Admin\DataGrids\Marketing\Communications\NewsLetterDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct NewsLetterDataGrid;

impl NewsLetterDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.communications.subscribers.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for NewsLetterDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Communications\\NewsLetterDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("subscribers_list").select([
            "subscribers_list.id",
            "subscribers_list.is_subscribed as status",
            "subscribers_list.email",
        ]);

        grid.add_filter("status", "subscribers_list.is_subscribed");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("subscribed"),
                "type": "boolean",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| {
                if is_truthy(&row["status"]) {
                    json!(label("true"))
                } else {
                    json!(label("false"))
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

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.communications.subscribers.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.communications.subscribers.index.datagrid.edit",
                "GET",
                "admin.marketing.communications.subscribers.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.communications.subscribers.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.communications.subscribers.index.datagrid.delete",
                "DELETE",
                "admin.marketing.communications.subscribers.delete",
                "id",
            ));
        }

        Ok(())
    }
}
