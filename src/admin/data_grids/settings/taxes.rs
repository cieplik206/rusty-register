//! Ports of `Webkul\Admin\DataGrids\Settings\TaxCategoryDataGrid` and `TaxRateDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct TaxCategoryDataGrid;

impl TaxCategoryDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

impl Grid for TaxCategoryDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\TaxCategoryDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("tax_categories").select(("id", "name", "code"))
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": trans("admin::app.settings.taxes.categories.index.datagrid.id", &[]),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        for index in ["name", "code"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": trans(&format!("admin::app.settings.taxes.categories.index.datagrid.{index}"), &[]),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.taxes.tax_categories.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.taxes.categories.index.datagrid.edit",
                "GET",
                "admin.settings.taxes.categories.edit",
                "id",
            ));
        }

        if acl::has_permission("settings.taxes.tax_categories.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.taxes.categories.index.datagrid.delete",
                "DELETE",
                "admin.settings.taxes.categories.delete",
                "id",
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct TaxRateDataGrid;

impl TaxRateDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

impl Grid for TaxRateDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\TaxRateDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("tax_rates").select([
            "id",
            "identifier",
            "state",
            "country",
            "zip_code",
            "zip_from",
            "zip_to",
            "tax_rate",
        ])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        let label = |key: &str| trans(&format!("admin::app.settings.taxes.rates.index.datagrid.{key}"), &[]);

        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "identifier",
            "label": label("identifier"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "state",
                "label": label("state"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(|row| match &row["state"] {
                Value::Null => json!("*"),
                Value::String(state) if state.is_empty() || state == "0" => json!("*"),
                state => state.clone(),
            }),
        )?;

        for (index, key) in [
            ("country", "country"),
            ("zip_code", "zip-code"),
            ("zip_from", "zip-from"),
            ("zip_to", "zip-to"),
        ] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(key),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        grid.add_column(ColumnDefinition::new(json!({
            "index": "tax_rate",
            "label": label("tax-rate"),
            "type": "integer",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.taxes.tax_rates.edit") {
            let mut action = route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.taxes.rates.index.datagrid.edit",
                "GET",
                "admin.settings.taxes.rates.edit",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("settings.taxes.tax_rates.delete") {
            let mut action = route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.taxes.rates.index.datagrid.delete",
                "DELETE",
                "admin.settings.taxes.rates.delete",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        Ok(())
    }
}
