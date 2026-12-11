//! Port of `Webkul\Admin\DataGrids\Marketing\Communications\EmailTemplateDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::unnamed_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct EmailTemplateDataGrid;

impl EmailTemplateDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.communications.templates.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for EmailTemplateDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Communications\\EmailTemplateDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("marketing_templates").select(["id", "name", "status"]);

        grid.add_filter("status", "status");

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

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("active"), "value": "active" },
                    { "label": label("inactive"), "value": "inactive" },
                    { "label": label("draft"), "value": "draft" },
                ],
                "sortable": true,
            }))
            .closure(|row| match row["status"].as_str() {
                Some(status @ ("active" | "inactive" | "draft")) => json!(label(status)),
                _ => Value::Null,
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.communications.email_templates.edit") {
            grid.add_action(unnamed_action(
                "icon-edit",
                "admin::app.marketing.communications.templates.index.datagrid.edit",
                "GET",
                "admin.marketing.communications.email_templates.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.communications.email_templates.delete") {
            grid.add_action(unnamed_action(
                "icon-delete",
                "admin::app.marketing.communications.templates.index.datagrid.delete",
                "DELETE",
                "admin.marketing.communications.email_templates.delete",
                "id",
            ));
        }

        Ok(())
    }
}
