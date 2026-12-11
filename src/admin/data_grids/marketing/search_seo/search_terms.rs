//! Port of `Webkul\Admin\DataGrids\Marketing\SearchSEO\SearchTermDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::marketing::{channel_options, locale_options, mass_action};
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::{self, trans};

#[derive(Debug, Default)]
pub struct SearchTermDataGrid;

impl SearchTermDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.search-seo.search-terms.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for SearchTermDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\SearchSEO\\SearchTermDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("search_terms")
            .select([
                "search_terms.id",
                "search_terms.term",
                "search_terms.results",
                "search_terms.uses",
                "search_terms.redirect_url",
                "search_terms.channel_id",
                "channel_translations.name as channel_name",
                "search_terms.locale",
            ])
            .left_join(
                "channel_translations",
                col("search_terms.channel_id").eq(col("channel_translations.channel_id"))
                    & col("channel_translations.locale").eq(translator::locale()),
            );

        grid.add_filter("channel_id", "search_terms.channel_id");
        grid.add_filter("locale", "search_terms.locale");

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
            "index": "term",
            "label": label("search-query"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        for index in ["results", "uses"] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(index),
                "type": "integer",
                "filterable": true,
                "sortable": true,
            })))?;
        }

        grid.add_column(ColumnDefinition::new(json!({
            "index": "redirect_url",
            "label": label("redirect-url"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "channel_id",
            "label": label("channel"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": channel_options(),
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "locale",
            "label": label("locale"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": locale_options(),
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.search_terms.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.search-seo.search-terms.index.datagrid.edit",
                "GET",
                "admin.marketing.search_seo.search_terms.update",
                "id",
            ));
        }

        if acl::has_permission("marketing.search_seo.search_terms.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.search-seo.search-terms.index.datagrid.delete",
                "DELETE",
                "admin.marketing.search_seo.search_terms.delete",
                "id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.search_terms.delete") {
            grid.add_mass_action(mass_action(
                "admin::app.marketing.search-seo.search-terms.index.datagrid.delete",
                "POST",
                "admin.marketing.search_seo.search_terms.mass_delete",
            ));
        }

        Ok(())
    }
}
