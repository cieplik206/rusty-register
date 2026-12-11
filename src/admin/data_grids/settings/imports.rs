//! Port of `Webkul\Admin\DataGrids\Settings\DataTransfer\ImportDataGrid`.

use laravel::db::{self, Builder};
use serde_json::{Value, json};

use crate::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState};
use crate::data_transfer::import;
use crate::support::acl;
use crate::support::core::config::display;
use crate::support::php::e;
use crate::support::routes;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct ImportDataGrid;

impl ImportDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.settings.data-transfer.imports.index.datagrid.{key}"),
        &[],
    )
}

fn url(route: &str, row: &serde_json::Map<String, Value>) -> String {
    routes::url(route, vec![display(&row["id"]).into()]).unwrap_or_default()
}

/// The row's state, as `Import::isInProgress($row->state)` reads it.
fn in_progress(row: &serde_json::Map<String, Value>) -> bool {
    import::is_in_progress(row.get("state").and_then(Value::as_str))
}

/// A link to download one of the import's files.
fn file_link(route: &str, row: &serde_json::Map<String, Value>, path: &Value) -> Value {
    json!(format!(
        "<a href=\"{}\" class=\"cursor-pointer text-blue-600 hover:underline\">{}</a>",
        url(route, row),
        e(&display(path))
    ))
}

impl Grid for ImportDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Settings\\DataTransfer\\ImportDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("imports").select([
            "id",
            "state",
            "file_path",
            "error_file_path",
            "started_at",
            "completed_at",
            "summary",
        ])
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
            "index": "state",
            "label": label("state"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "file_path",
                "label": label("uploaded-file"),
                "type": "string",
            }))
            .closure(|row| file_link("admin.settings.data_transfer.imports.download", row, &row["file_path"])),
        )?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "error_file_path",
                "label": label("error-file"),
                "type": "string",
            }))
            .closure(|row| {
                if display(&row["error_file_path"]).is_empty() {
                    return json!("");
                }

                file_link(
                    "admin.settings.data_transfer.imports.download_error_report",
                    row,
                    &row["error_file_path"],
                )
            }),
        )?;

        for (index, key) in [("started_at", "started-at"), ("completed_at", "completed-at")] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(key),
                "type": "date",
                "filterable": true,
                "filterable_type": "date_range",
                "sortable": true,
            })))?;
        }

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "summary",
                "label": label("summary"),
                "type": "string",
            }))
            .closure(|row| {
                let summary = match &row["summary"] {
                    Value::String(text) if !text.is_empty() => serde_json::from_str(text).unwrap_or(Value::Null),
                    Value::Object(summary) if !summary.is_empty() => Value::Object(summary.clone()),
                    _ => return json!(""),
                };

                let Value::Object(summary) = summary else {
                    return json!("");
                };

                let stats: Vec<String> = summary
                    .iter()
                    .map(|(kind, value)| format!("{}: {}", label(kind), display(value)))
                    .collect();

                json!(stats.join(", "))
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        // The PHP action picks its icon and title by the row's state; the port's actions hold a
        // fixed icon, so each state gets its own action under the same index.
        if acl::has_permission("settings.data_transfer.imports.import") {
            for (icon, title, shown_while_in_progress) in
                [("icon-repeat", "view-progress", true), ("icon-view", "import", false)]
            {
                grid.add_action(ActionDefinition {
                    index: Some("import".to_owned()),
                    icon: Some(json!(icon)),
                    title: Some(Computed::Value(json!(label(title)))),
                    method: Some("GET".to_owned()),
                    url: Some(Computed::closure(|row| {
                        json!(url("admin.settings.data_transfer.imports.import", row))
                    })),
                    condition: Some(Computed::closure(move |row| {
                        json!(in_progress(row) == shown_while_in_progress)
                    })),
                });
            }
        }

        for (permission, index, icon, method, route) in [
            (
                "settings.data_transfer.imports.edit",
                "edit",
                "icon-edit",
                "GET",
                "admin.settings.data_transfer.imports.edit",
            ),
            (
                "settings.data_transfer.imports.delete",
                "delete",
                "icon-delete",
                "DELETE",
                "admin.settings.data_transfer.imports.delete",
            ),
        ] {
            if !acl::has_permission(permission) {
                continue;
            }

            grid.add_action(ActionDefinition {
                index: Some(index.to_owned()),
                icon: Some(json!(icon)),
                title: Some(Computed::Value(json!(label(index)))),
                method: Some(method.to_owned()),
                url: Some(Computed::closure(move |row| json!(url(route, row)))),
                condition: None,
            });
        }

        Ok(())
    }
}
