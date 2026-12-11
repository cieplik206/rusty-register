//! Port of `Webkul\Admin\DataGrids\Settings\ChannelDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::translator::trans;
use crate::support::{acl, core};

#[derive(Debug, Default)]
pub struct ChannelDataGrid;

impl ChannelDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.settings.channels.index.datagrid.{key}"), &[])
}

impl Grid for ChannelDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\ChannelDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let locale = core::current().requested_locale_code();

        let query = db::table("channels")
            .left_join(
                "channel_translations",
                col("channel_translations.channel_id").eq(col("channels.id"))
                    & col("channel_translations.locale").eq(locale),
            )
            .select([
                "channels.id",
                "channels.code",
                "channel_translations.locale",
                "channel_translations.name as translated_name",
                "channels.hostname",
            ]);

        grid.add_filter("id", "channels.id");
        grid.add_filter("code", "channels.code");
        grid.add_filter("hostname", "channels.hostname");
        grid.add_filter("translated_name", "channel_translations.name");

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

        for (index, key) in [("code", "code"), ("translated_name", "name"), ("hostname", "host-name")] {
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
        for (permission, index, icon, method, route) in [
            (
                "settings.channels.edit",
                "edit",
                "icon-edit",
                "GET",
                "admin.settings.channels.edit",
            ),
            (
                "settings.channels.delete",
                "delete",
                "icon-delete",
                "DELETE",
                "admin.settings.channels.delete",
            ),
        ] {
            if !acl::has_permission(permission) {
                continue;
            }

            let mut action = route_action(
                index,
                icon,
                &format!("admin::app.settings.channels.index.datagrid.{index}"),
                method,
                route,
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        Ok(())
    }
}
