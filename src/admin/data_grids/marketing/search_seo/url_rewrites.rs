//! Port of `Webkul\Admin\DataGrids\Marketing\SearchSEO\URLRewriteDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::marketing::{locale_options, mass_action};
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct URLRewriteDataGrid;

impl URLRewriteDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.search-seo.url-rewrites.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for URLRewriteDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\SearchSEO\\URLRewriteDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("url_rewrites").select([
            "url_rewrites.id",
            "url_rewrites.entity_type",
            "url_rewrites.request_path",
            "url_rewrites.target_path",
            "url_rewrites.redirect_type",
            "url_rewrites.locale",
        ]);

        grid.add_filter("locale", "url_rewrites.locale");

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
            "index": "entity_type",
            "label": label("for"),
            "type": "string",
            "searchable": false,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": [
                { "label": label("product"), "value": "product" },
                { "label": label("category"), "value": "category" },
                { "label": label("cms-page"), "value": "cms_page" },
            ],
            "sortable": true,
        })))?;

        for (index, key) in [("request_path", "request-path"), ("target_path", "target-path")] {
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
            "index": "redirect_type",
            "label": label("redirect-type"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": [
                { "label": label("temporary-redirect"), "value": 302 },
                { "label": label("permanent-redirect"), "value": 301 },
            ],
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
        if acl::has_permission("marketing.search_seo.url_rewrites.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.search-seo.url-rewrites.index.datagrid.edit",
                "GET",
                "admin.marketing.search_seo.url_rewrites.update",
                "id",
            ));
        }

        if acl::has_permission("marketing.search_seo.url_rewrites.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.search-seo.url-rewrites.index.datagrid.delete",
                "DELETE",
                "admin.marketing.search_seo.url_rewrites.delete",
                "id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.url_rewrites.delete") {
            grid.add_mass_action(mass_action(
                "admin::app.marketing.search-seo.url-rewrites.index.datagrid.delete",
                "POST",
                "admin.marketing.search_seo.url_rewrites.mass_delete",
            ));
        }

        Ok(())
    }
}
