//! Port of `Webkul\Admin\DataGrids\Sales\RMA\StatusDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use super::{enabled_options, id_action, mass_delete, mass_update, status_badge, truthy};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::rma::RMAStatus;
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::php;
use crate::support::translator::trans;

const LABELS: &str = "admin::app.sales.rma.rma-status.index.datagrid";

#[derive(Debug)]
pub struct StatusDataGrid {
    /// `$this->rmaStatusRepository->all(['color as label', 'color as value'])`.
    color_options: Vec<Value>,
}

impl StatusDataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        let color_options = RMAStatus::query()
            .get()
            .await?
            .into_iter()
            .map(|status| json!({ "label": status.color, "value": status.color }))
            .collect();

        Ok(DataGrid::new(Self { color_options }))
    }
}

fn label(key: &str) -> String {
    trans(&format!("{LABELS}.{key}"), &[])
}

impl Grid for StatusDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\StatusDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("rma_statuses").select(["id", "title", "color", "status", "default"])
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
            "index": "title",
            "label": label("title"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "color",
                "label": label("color"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
                "filterable_type": "dropdown",
                "filterable_options": self.color_options,
            }))
            .closure(|row| {
                if !truthy(&row["color"]) {
                    return Value::Null;
                }

                let color = php::e(&display(&row["color"]));

                json!(format!(
                    "<p class=\"label-active\" style=\"background: {color};\">{color}</p>"
                ))
            }),
        )?;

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

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.statuses.edit") {
            grid.add_action(id_action(
                "icon-edit",
                &format!("{LABELS}.edit"),
                "GET",
                "admin.sales.rma.statuses.edit",
            ));
        }

        if acl::has_permission("sales.rma.statuses.delete") {
            grid.add_action(id_action(
                "icon-delete",
                &format!("{LABELS}.delete"),
                "DELETE",
                "admin.sales.rma.statuses.delete",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.statuses.edit") {
            grid.add_mass_action(mass_update(LABELS, "admin.sales.rma.statuses.mass_update"));
        }

        if acl::has_permission("sales.rma.statuses.delete") {
            grid.add_mass_action(mass_delete(LABELS, "admin.sales.rma.statuses.mass_delete"));
        }

        Ok(())
    }
}
