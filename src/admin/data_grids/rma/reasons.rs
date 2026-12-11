//! Port of `Webkul\Admin\DataGrids\Sales\RMA\ReasonDataGrid`.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Expr, col};
use serde_json::{Value, json};

use super::{enabled_options, group_concat, id_action, mass_delete, mass_update, status_badge, truthy};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::php;
use crate::support::translator::trans;

const LABELS: &str = "admin::app.sales.rma.reasons.index.datagrid";

#[derive(Debug, Default)]
pub struct ReasonDataGrid;

impl ReasonDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("{LABELS}.{key}"), &[])
}

fn resolution_types() -> String {
    group_concat("rma_reason_resolutions.resolution_type", ", ")
}

impl Grid for ReasonDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\RMA\\ReasonDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("rma_reasons")
            .select([
                "rma_reasons.id",
                "rma_reasons.title",
                "rma_reasons.status",
                "rma_reasons.position",
                "rma_reasons.created_at",
            ])
            .add_select([Expr::from(db::raw!(AssertSqlSafe(resolution_types()))).alias("resolution_types")])
            .left_join(
                "rma_reason_resolutions",
                col("rma_reasons.id").eq(col("rma_reason_resolutions.rma_reason_id")),
            )
            .group_by([
                "rma_reasons.id",
                "rma_reasons.title",
                "rma_reasons.status",
                "rma_reasons.position",
                "rma_reasons.created_at",
            ]);

        grid.add_filter("id", "rma_reasons.id");
        grid.add_filter("created_at", "rma_reasons.created_at");
        grid.add_filter("resolution_types", &resolution_types());

        query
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
            "label": label("reason"),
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

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "resolution_types",
                "label": trans("admin::app.configuration.index.sales.rma.resolution-type", &[]),
                "type": "string",
                "searchable": false,
                "filterable": false,
                "sortable": false,
            }))
            .closure(|row| {
                if !truthy(&row["resolution_types"]) {
                    return Value::Null;
                }

                json!(php::ucwords(&display(&row["resolution_types"]).replace('_', " ")))
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "position",
            "label": trans("admin::app.catalog.categories.create.position", &[]),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("created-at"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "sortable": true,
            "filterable_type": "date_range",
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.reasons.edit") {
            let mut edit = id_action(
                "icon-edit",
                &format!("{LABELS}.edit"),
                "GET",
                "admin.sales.rma.reasons.edit",
            );
            edit.index = Some("edit".to_owned());

            grid.add_action(edit);
        }

        if acl::has_permission("sales.rma.reasons.delete") {
            grid.add_action(id_action(
                "icon-delete",
                &format!("{LABELS}.delete"),
                "DELETE",
                "admin.sales.rma.reasons.delete",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.rma.reasons.edit") {
            grid.add_mass_action(mass_update(LABELS, "admin.sales.rma.reasons.mass_update"));
        }

        if acl::has_permission("sales.rma.reasons.delete") {
            grid.add_mass_action(mass_delete(LABELS, "admin.sales.rma.reasons.mass_delete"));
        }

        Ok(())
    }
}
