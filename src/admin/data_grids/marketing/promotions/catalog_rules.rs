//! Port of `Webkul\Admin\DataGrids\Marketing\Promotions\CatalogRuleDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::unnamed_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct CatalogRuleDataGrid;

impl CatalogRuleDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.promotions.catalog-rules.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for CatalogRuleDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Promotions\\CatalogRuleDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("catalog_rules").select([
            "catalog_rules.id",
            "name",
            "status",
            "starts_from",
            "ends_till",
            "sort_order",
        ]);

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

        for (index, key) in [("starts_from", "start"), ("ends_till", "end")] {
            grid.add_column(
                ColumnDefinition::new(json!({
                    "index": index,
                    "label": label(key),
                    "type": "datetime",
                    "filterable": true,
                    "filterable_type": "datetime_range",
                    "local_time": true,
                    "sortable": true,
                }))
                .closure(move |row| match row.get(index) {
                    None | Some(Value::Null) => json!("-"),
                    Some(value) => value.clone(),
                }),
            )?;
        }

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
                if is_truthy(row.get("status").unwrap_or(&Value::Null)) {
                    json!(label("active"))
                } else {
                    json!(label("inactive"))
                }
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "sort_order",
            "label": label("priority"),
            "type": "integer",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.promotions.catalog_rules.edit") {
            grid.add_action(unnamed_action(
                "icon-edit",
                "admin::app.marketing.promotions.catalog-rules.index.datagrid.edit",
                "GET",
                "admin.marketing.promotions.catalog_rules.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.promotions.catalog_rules.delete") {
            grid.add_action(unnamed_action(
                "icon-delete",
                "admin::app.marketing.promotions.catalog-rules.index.datagrid.delete",
                "DELETE",
                "admin.marketing.promotions.catalog_rules.delete",
                "id",
            ));
        }

        Ok(())
    }
}
