//! Port of `Webkul\Admin\DataGrids\Marketing\SearchSEO\SitemapDataGrid`.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::channel_options;
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::sitemap::clean_path;
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::core::grammar::group_concat;
use crate::support::translator::{self, trans};

#[derive(Debug, Default)]
pub struct SitemapDataGrid;

impl SitemapDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.search-seo.sitemaps.index.datagrid.{key}"),
        &[],
    )
}

impl Grid for SitemapDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\SearchSEO\\SitemapDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let channel = group_concat(
            "channel_translations.name",
            ", ",
            false,
            Some("channel_translations.name"),
        );
        let channel_hostnames = group_concat(
            "CONCAT_WS('::', channels.id, channels.code, channels.hostname)",
            "||",
            true,
            None,
        );

        let query = db::table("sitemaps")
            .select(["sitemaps.id", "sitemaps.file_name", "sitemaps.path"])
            .add_select([
                db::raw!(AssertSqlSafe(channel)).alias("channel"),
                db::raw!(AssertSqlSafe(channel_hostnames)).alias("channel_hostnames"),
            ])
            .left_join(
                "sitemap_channels",
                col("sitemaps.id").eq(col("sitemap_channels.sitemap_id")),
            )
            .left_join("channels", col("sitemap_channels.channel_id").eq(col("channels.id")))
            .left_join(
                "channel_translations",
                col("channels.id").eq(col("channel_translations.channel_id"))
                    & col("channel_translations.locale").eq(translator::locale()),
            )
            .group_by(["sitemaps.id", "sitemaps.file_name", "sitemaps.path"]);

        grid.add_filter("id", "sitemaps.id");
        grid.add_filter("channel", "sitemap_channels.channel_id");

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

        grid.add_column(ColumnDefinition::new(json!({
            "index": "file_name",
            "label": label("file-name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "path",
            "label": label("path"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "url",
                "label": label("link-for-google"),
                "type": "string",
            }))
            .closure(|row| json!(build_channel_urls(row))),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("marketing.search_seo.sitemaps.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.marketing.search-seo.sitemaps.index.datagrid.edit",
                "GET",
                "admin.marketing.search_seo.sitemaps.edit",
                "id",
            ));
        }

        if acl::has_permission("marketing.search_seo.sitemaps.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.marketing.search-seo.sitemaps.index.datagrid.delete",
                "DELETE",
                "admin.marketing.search_seo.sitemaps.delete",
                "id",
            ));
        }

        Ok(())
    }
}

/// `buildChannelUrls($row)`: the URL of the index each channel of the sitemap is written to.
fn build_channel_urls(row: &crate::data_grid::Row) -> Vec<String> {
    let file_name = display(row.get("file_name").unwrap_or(&Value::Null));
    let (stem, extension) = match file_name.rsplit_once('.') {
        Some((stem, extension)) => (stem.to_owned(), extension.to_owned()),
        None => (file_name.clone(), String::new()),
    };
    let path = display(row.get("path").unwrap_or(&Value::Null));
    let id = display(row.get("id").unwrap_or(&Value::Null));

    display(row.get("channel_hostnames").unwrap_or(&Value::Null))
        .split("||")
        .filter(|triple| !triple.is_empty() && *triple != "0")
        .filter_map(|triple| {
            let mut parts = triple.splitn(3, "::");
            let channel_id = parts.next().unwrap_or_default();
            let channel_code = parts.next()?;
            let hostname = normalize_hostname(parts.next())?;

            let file = clean_path(&format!(
                "sitemaps/{channel_code}/{path}/{stem}-{id}-{channel_id}.{extension}"
            ));

            Some(format!("{hostname}/storage/{file}"))
        })
        .collect()
}

/// `normalizeHostname($hostname)`: an absolute URL without a trailing slash, `None` when empty.
fn normalize_hostname(hostname: Option<&str>) -> Option<String> {
    let hostname = hostname.unwrap_or_default().trim().trim_end_matches('/');

    if hostname.is_empty() {
        return None;
    }

    let lower = hostname.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(hostname.to_owned())
    } else {
        Some(format!("https://{hostname}"))
    }
}
