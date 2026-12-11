//! Port of `Webkul\Admin\DataGrids\Catalog\CategoryDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState, MassActionDefinition};
use crate::models::category::CategoryTranslation;
use crate::support::core::config::is_truthy;
use crate::support::translator::{self, trans};
use crate::support::{acl, routes};

#[derive(Debug, Default)]
pub struct CategoryDataGrid {
    parent_options: Vec<Value>,
}

impl CategoryDataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        Ok(DataGrid::new(Self {
            parent_options: parent_category_options().await?,
        }))
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.catalog.categories.index.datagrid.{key}"), &[])
}

/// `getParentCategoryOptions()`: the names, in the current locale, of the categories that have
/// children, sorted.
async fn parent_category_options() -> laravel::Result<Vec<Value>> {
    let parent_ids: Vec<Option<u32>> = db::table("categories").pluck("parent_id").await?;
    let parent_ids: Vec<u32> = parent_ids.into_iter().flatten().filter(|id| *id != 0).collect();

    if parent_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut names: Vec<String> = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.is_in(parent_ids))
        .filter(CategoryTranslation::locale.eq(translator::locale()))
        .pluck(CategoryTranslation::name)
        .await?
        .into_iter()
        .filter(|name: &String| !name.is_empty())
        .collect();

    names.sort();
    names.dedup();

    Ok(names
        .into_iter()
        .map(|name| json!({ "label": name, "value": name }))
        .collect())
}

/// `addMassAction([...])` without an icon.
fn mass_action(title_key: &str, route: &str, options: Option<Vec<Value>>) -> MassActionDefinition {
    MassActionDefinition {
        icon: None,
        title: Some(label(title_key)),
        method: Some("POST".to_owned()),
        url: Some(json!(routes::url(route, vec![]).unwrap_or_default())),
        options,
    }
}

/// The active and inactive options of the status column and the status mass update.
fn status_options() -> Vec<Value> {
    vec![
        json!({ "label": label("active"), "value": 1 }),
        json!({ "label": label("inactive"), "value": 0 }),
    ]
}

impl Grid for CategoryDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Catalog\\CategoryDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "category_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let locale = translator::locale();

        let query = db::table("categories")
            .select([
                "categories.id as category_id",
                "category_translations.name",
                "parent_translations.name as parent_name",
                "categories.position",
                "categories.status",
                "category_translations.locale",
            ])
            .left_join(
                "category_translations",
                col("categories.id").eq(col("category_translations.category_id"))
                    & col("category_translations.locale").eq(locale.as_str()),
            )
            .left_join(
                "categories as parent_categories",
                col("parent_categories.id").eq(col("categories.parent_id")),
            )
            .left_join(
                "category_translations as parent_translations",
                col("parent_categories.id").eq(col("parent_translations.category_id"))
                    & col("parent_translations.locale").eq(locale.as_str()),
            )
            .filter(col("category_translations.locale").eq(locale.as_str()))
            .group_by([
                "categories.id",
                "category_translations.name",
                "parent_translations.name",
                "categories.position",
                "categories.status",
                "category_translations.locale",
            ]);

        grid.add_filter("category_id", "categories.id");
        grid.add_filter("name", "category_translations.name");
        grid.add_filter("parent_name", "parent_translations.name");
        grid.add_filter("position", "categories.position");
        grid.add_filter("status", "categories.status");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "category_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "parent_name",
            "label": label("parent-category"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": self.parent_options,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "position",
            "label": label("position"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "boolean",
                "filterable": true,
                "filterable_options": status_options(),
                "sortable": true,
            }))
            .closure(|row| {
                if is_truthy(&row["status"]) {
                    json!(format!(
                        "<span class=\"badge badge-md badge-success\">{}</span>",
                        label("active")
                    ))
                } else {
                    json!(format!(
                        "<span class=\"badge badge-md badge-danger\">{}</span>",
                        label("inactive")
                    ))
                }
            }),
        )?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.categories.edit") {
            let mut action = route_action(
                "",
                "icon-edit",
                "admin::app.catalog.categories.index.datagrid.edit",
                "GET",
                "admin.catalog.categories.edit",
                "category_id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("catalog.categories.delete") {
            let mut action = route_action(
                "",
                "icon-delete",
                "admin::app.catalog.categories.index.datagrid.delete",
                "DELETE",
                "admin.catalog.categories.delete",
                "category_id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("catalog.categories.delete") {
            grid.add_mass_action(mass_action("delete", "admin.catalog.categories.mass_delete", None));
        }

        if acl::has_permission("catalog.categories.edit") {
            grid.add_mass_action(mass_action(
                "update-status",
                "admin.catalog.categories.mass_update",
                Some(status_options()),
            ));
        }

        Ok(())
    }
}
