//! Port of `Webkul\Admin\DataGrids\Marketing\Communications\CampaignDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::marketing::unnamed_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct CampaignDataGrid;

impl CampaignDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.communications.campaigns.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for CampaignDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Communications\\CampaignDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("marketing_campaigns").select(["id", "name", "subject", "status"]);

        grid.add_filter("status", "marketing_campaigns.status");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "sortable": true,
            "filterable": true,
        })))?;

        for index in ["name", "subject"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(index),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
            })))?;
        }

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "boolean",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_options": [
                    { "label": label("active"), "value": 1 },
                    { "label": label("inactive"), "value": 0 },
                ],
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
        if acl::has_permission("marketing.communications.campaigns.edit") {
            grid.add_action(unnamed_action(
                "icon-edit",
                "admin::app.marketing.communications.campaigns.index.datagrid.edit",
                "GET",
                "admin.marketing.communications.campaigns.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.communications.campaigns.delete") {
            grid.add_action(unnamed_action(
                "icon-delete",
                "admin::app.marketing.communications.campaigns.index.datagrid.delete",
                "DELETE",
                "admin.marketing.communications.campaigns.delete",
                "id",
            ));
        }

        Ok(())
    }
}
