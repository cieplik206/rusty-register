//! Port of `Webkul\Admin\DataGrids\Catalog\AttributeDataGrid`.

use laravel::db::{self, Builder};
use serde_json::json;

use crate::admin::data_grids::{mass_action, route_action};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct AttributeDataGrid;

impl AttributeDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.catalog.attributes.index.datagrid.{key}"), &[])
}

/// A boolean column shown as `true` or `false`.
fn boolean_column(index: &'static str, label_key: &str) -> ColumnDefinition {
    ColumnDefinition::new(json!({
        "index": index,
        "label": label(label_key),
        "type": "boolean",
        "searchable": true,
        "filterable": true,
        "sortable": true,
    }))
    .closure(move |row| {
        if is_truthy(&row[index]) {
            json!(label("true"))
        } else {
            json!(label("false"))
        }
    })
}

impl Grid for AttributeDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Catalog\\AttributeDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("attributes").select([
            "id",
            "code",
            "admin_name",
            "type",
            "is_required",
            "is_unique",
            "value_per_locale",
            "value_per_channel",
            "created_at",
        ])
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
            "index": "code",
            "label": label("code"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "admin_name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        let type_options: Vec<_> = [
            ("text", "text"),
            ("textarea", "textarea"),
            ("price", "price"),
            ("boolean", "boolean"),
            ("select", "select"),
            ("multiselect", "multiselect"),
            ("date-time", "datetime"),
            ("date", "date"),
            ("image", "image"),
            ("file", "file"),
            ("checkbox", "checkbox"),
        ]
        .into_iter()
        .map(|(key, value)| json!({ "label": label(key), "value": value }))
        .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "type",
            "label": label("type"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": type_options,
            "sortable": true,
        })))?;

        grid.add_column(boolean_column("is_required", "required"))?;
        grid.add_column(boolean_column("is_unique", "unique"))?;
        grid.add_column(boolean_column("value_per_locale", "locale-based"))?;
        grid.add_column(boolean_column("value_per_channel", "channel-based"))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("created-at"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.attributes.edit") {
            let mut action = route_action(
                "",
                "icon-edit",
                "admin::app.catalog.attributes.index.datagrid.edit",
                "GET",
                "admin.catalog.attributes.edit",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("catalog.attributes.delete") {
            let mut action = route_action(
                "",
                "icon-delete",
                "admin::app.catalog.attributes.index.datagrid.delete",
                "DELETE",
                "admin.catalog.attributes.delete",
                "id",
            );
            action.index = None;
            grid.add_action(action);
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.attributes.delete") {
            grid.add_mass_action(mass_action(
                "icon-delete",
                "admin::app.catalog.attributes.index.datagrid.delete",
                "POST",
                "admin.catalog.attributes.mass_delete",
            ));
        }

        Ok(())
    }
}
