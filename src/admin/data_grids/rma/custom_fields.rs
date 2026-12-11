//! Port of `Webkul\Admin\DataGrids\Sales\RMA\CustomFieldDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use super::{enabled_options, id_action, mass_delete, mass_update, truthy};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

const LABELS: &str = "admin::app.sales.rma.custom-field.index.datagrid";

#[derive(Debug, Default)]
pub struct CustomFieldDataGrid;

impl CustomFieldDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("{LABELS}.{key}"), &[])
}

/// `<span class="label-active">` for a set flag, `label-info` otherwise.
fn badge(set: bool, yes: &str, no: &str) -> Value {
    if set {
        json!(format!("<span class=\"label-active\">{}</span>", label(yes)))
    } else {
        json!(format!("<span class=\"label-info\">{}</span>", label(no)))
    }
}

impl Grid for CustomFieldDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\CustomFieldDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("rma_custom_fields").select(["id", "code", "label", "type", "is_required", "position", "status"])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "searchable": true,
            "sortable": true,
            "filterable": true,
        })))?;

        for index in ["code", "label", "type"] {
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
                "index": "is_required",
                "label": label("required"),
                "type": "string",
                "searchable": false,
                "sortable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("yes"), "value": 1 },
                    { "label": label("no"), "value": 0 },
                ],
            }))
            .closure(|row| badge(truthy(&row["is_required"]), "yes", "no")),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "string",
                "searchable": true,
                "sortable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": enabled_options(LABELS),
            }))
            .closure(|row| badge(truthy(&row["status"]), "enabled", "disabled")),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.custom-fields.edit") {
            grid.add_action(id_action(
                "icon-edit",
                &format!("{LABELS}.edit"),
                "GET",
                "admin.sales.rma.custom_fields.edit",
            ));
        }

        if acl::has_permission("sales.rma.custom-fields.delete") {
            grid.add_action(id_action(
                "icon-delete",
                &format!("{LABELS}.delete"),
                "DELETE",
                "admin.sales.rma.custom_fields.delete",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.custom-fields.edit") {
            grid.add_mass_action(mass_update(LABELS, "admin.sales.rma.custom_fields.mass_update"));
        }

        if acl::has_permission("sales.rma.custom-fields.delete") {
            grid.add_mass_action(mass_delete(LABELS, "admin.sales.rma.custom_fields.mass_delete"));
        }

        Ok(())
    }
}
