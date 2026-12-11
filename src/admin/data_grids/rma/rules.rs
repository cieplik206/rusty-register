//! Port of `Webkul\Admin\DataGrids\Sales\RMA\RulesDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use super::{enabled_options, id_action, mass_delete, mass_update, status_badge, truthy};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

const LABELS: &str = "admin::app.sales.rma.rules.index.datagrid";

#[derive(Debug, Default)]
pub struct RulesDataGrid;

impl RulesDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("{LABELS}.{key}"), &[])
}

impl Grid for RulesDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\RulesDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("rma_rules").select(["id", "name", "status", "return_period"])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "searchable": true,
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
                "searchable": false,
                "filterable": true,
                "sortable": true,
                "filterable_type": "dropdown",
                "filterable_options": enabled_options(LABELS),
            }))
            .closure(|row| status_badge(LABELS, truthy(&row["status"]))),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "return_period",
            "label": label("return-period"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.rules.edit") {
            grid.add_action(id_action(
                "icon-edit",
                &format!("{LABELS}.edit"),
                "GET",
                "admin.sales.rma.rules.edit",
            ));
        }

        if acl::has_permission("sales.rma.rules.delete") {
            grid.add_action(id_action(
                "icon-delete",
                &format!("{LABELS}.delete"),
                "DELETE",
                "admin.sales.rma.rules.delete",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.rules.edit") {
            grid.add_mass_action(mass_update(LABELS, "admin.sales.rma.rules.mass_update"));
        }

        if acl::has_permission("sales.rma.rules.delete") {
            grid.add_mass_action(mass_delete(LABELS, "admin.sales.rma.rules.mass_delete"));
        }

        Ok(())
    }
}
