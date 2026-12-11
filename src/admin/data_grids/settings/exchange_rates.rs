//! Port of `Webkul\Admin\DataGrids\Settings\ExchangeRatesDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct ExchangeRatesDataGrid;

impl ExchangeRatesDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

impl Grid for ExchangeRatesDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\ExchangeRatesDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "currency_exchange_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("currency_exchange_rates")
            .left_join(
                "currencies",
                col("currency_exchange_rates.target_currency").eq(col("currencies.id")),
            )
            .select([
                "currency_exchange_rates.id as currency_exchange_id",
                "currencies.name as currency_name",
                "currency_exchange_rates.rate as currency_rate",
            ]);

        grid.add_filter("currency_exchange_id", "currency_exchange_rates.id");
        grid.add_filter("currency_name", "currencies.name");
        grid.add_filter("currency_rate", "currency_exchange_rates.rate");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "currency_exchange_id",
            "label": trans("admin::app.settings.exchange-rates.index.datagrid.id", &[]),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "currency_name",
            "label": trans("admin::app.settings.exchange-rates.index.datagrid.currency-name", &[]),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "currency_rate",
            "label": trans("admin::app.settings.exchange-rates.index.datagrid.exchange-rate", &[]),
            "type": "integer",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("settings.exchange_rates.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.settings.exchange-rates.index.datagrid.edit",
                "GET",
                "admin.settings.exchange_rates.edit",
                "currency_exchange_id",
            ));
        }

        if acl::has_permission("settings.exchange_rates.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.settings.exchange-rates.index.datagrid.delete",
                "DELETE",
                "admin.settings.exchange_rates.delete",
                "currency_exchange_id",
            ));
        }

        Ok(())
    }
}
