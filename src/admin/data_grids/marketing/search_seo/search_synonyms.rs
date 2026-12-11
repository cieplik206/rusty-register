//! Port of `Webkul\Admin\DataGrids\Marketing\SearchSEO\SearchSynonymDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::marketing::mass_action;
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct SearchSynonymDataGrid;

impl SearchSynonymDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.search-seo.search-synonyms.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for SearchSynonymDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\SearchSEO\\SearchSynonymDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("search_synonyms").select(["id", "name", "terms"])
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        for index in ["name", "terms"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(index),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.search_synonyms.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.search-seo.search-synonyms.index.datagrid.edit",
                "GET",
                "admin.marketing.search_seo.search_synonyms.update",
                "id",
            ));
        }

        if acl::has_permission("marketing.search_seo.search_synonyms.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.search-seo.search-synonyms.index.datagrid.delete",
                "DELETE",
                "admin.marketing.search_seo.search_synonyms.delete",
                "id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.search_synonyms.delete") {
            grid.add_mass_action(mass_action(
                "admin::app.marketing.search-seo.search-synonyms.index.datagrid.delete",
                "POST",
                "admin.marketing.search_seo.search_synonyms.mass_delete",
            ));
        }

        Ok(())
    }
}
