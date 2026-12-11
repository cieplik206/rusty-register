//! Port of `Webkul\Admin\DataGrids\CMS\CMSPageDataGrid`.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::marketing::{channel_options, mass_action, unnamed_action};
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::grammar::group_concat;
use crate::support::translator::{self, trans};

#[derive(Debug, Default)]
pub struct CMSPageDataGrid;

impl CMSPageDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.cms.index.datagrid.{key}"), &[])
}

impl Grid for CMSPageDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\CMS\\CMSPageDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let current_locale = translator::locale();

        let channel = group_concat(
            "channel_translations.name",
            ", ",
            false,
            Some("channel_translations.name"),
        );

        let query = db::table("cms_pages")
            .select([
                "cms_pages.id",
                "cms_page_translations.page_title",
                "cms_page_translations.url_key",
                "cms_page_translations.locale",
            ])
            .add_select([db::raw!(AssertSqlSafe(channel)).alias("channel")])
            .join(
                "cms_page_translations",
                col("cms_pages.id").eq(col("cms_page_translations.cms_page_id"))
                    & col("cms_page_translations.locale").eq(current_locale.clone()),
            )
            .left_join(
                "cms_page_channels",
                col("cms_pages.id").eq(col("cms_page_channels.cms_page_id")),
            )
            .left_join(
                "channel_translations",
                col("cms_page_channels.channel_id").eq(col("channel_translations.channel_id"))
                    & col("channel_translations.locale").eq(current_locale),
            )
            .group_by([
                "cms_pages.id",
                "cms_page_translations.locale",
                "cms_page_translations.page_title",
                "cms_page_translations.url_key",
            ]);

        grid.add_filter("id", "cms_pages.id");
        grid.add_filter("channel", "cms_page_channels.channel_id");
        grid.add_filter("locale", "cms_page_translations.locale");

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
            "index": "channel",
            "label": label("channel"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": channel_options(),
            "sortable": false,
        })))?;

        for (index, key) in [("page_title", "page-title"), ("url_key", "url-key")] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(key),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            })))?;
        }

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        // PHP's `target => _blank` is not an `Action` property, so the grid never sends it.
        grid.add_action(route_action(
            "url_key",
            "icon-view",
            "admin::app.cms.index.datagrid.view",
            "GET",
            "shop.cms.page",
            "url_key",
        ));

        if acl::has_permission("cms.edit") {
            grid.add_action(unnamed_action(
                "icon-edit",
                "admin::app.cms.index.datagrid.edit",
                "GET",
                "admin.cms.edit",
                "id",
            ));
        }

        if acl::has_permission("cms.delete") {
            grid.add_action(unnamed_action(
                "icon-delete",
                "admin::app.cms.index.datagrid.delete",
                "DELETE",
                "admin.cms.delete",
                "id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("cms.delete") {
            grid.add_mass_action(mass_action(
                "admin::app.cms.index.datagrid.delete",
                "POST",
                "admin.cms.mass_delete",
            ));
        }

        Ok(())
    }
}
