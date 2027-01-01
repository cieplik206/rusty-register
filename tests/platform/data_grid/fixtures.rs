//! Port of `DataGrid/tests/Fixtures/CartRuleFixtureDataGrid.php`.

use app::data_grid::{ActionDefinition, ColumnDefinition, Computed, DataGrid, Grid, GridState, MassActionDefinition};
use app::support::core::config::is_truthy;
use laravel::db::{self, Builder, col};
use serde_json::json;

/// A grid over the cart rules, scoped to the ones whose description carries the batch marker.
#[derive(Debug, Clone, Default)]
pub struct CartRuleFixtureDataGrid {
    pub batch: Option<String>,
}

impl CartRuleFixtureDataGrid {
    /// Create the grid scoped to the cart rules whose description carries the batch marker.
    pub fn new(batch: Option<&str>) -> Self {
        Self {
            batch: batch.map(str::to_owned),
        }
    }

    /// `new CartRuleFixtureDataGrid($batch)` as a `DataGrid`.
    pub fn data_grid(batch: Option<&str>) -> DataGrid {
        DataGrid::new(Self::new(batch))
    }
}

impl Grid for CartRuleFixtureDataGrid {
    /// Primary column.
    fn primary_column(&self) -> &'static str {
        "rule_id"
    }

    /// Prepare query builder. The id is aliased so the grid exercises a custom primary column
    /// and the `addFilter` mapping back onto the real table column.
    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let mut query_builder = db::table("cart_rules").select((
            col("cart_rules.id").alias("rule_id"),
            col("cart_rules.name"),
            col("cart_rules.action_type"),
            col("cart_rules.discount_amount"),
            col("cart_rules.sort_order"),
            col("cart_rules.status"),
            col("cart_rules.starts_from"),
            col("cart_rules.created_at"),
        ));

        if let Some(batch) = self.batch.as_deref().filter(|batch| !batch.is_empty()) {
            query_builder = query_builder.filter(col("cart_rules.description").eq(batch.to_owned()));
        }

        grid.add_filter("rule_id", "cart_rules.id");

        query_builder
    }

    /// Prepare columns.
    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "rule_id",
            "label": "ID",
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": "Name",
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "action_type",
            "label": "Action Type",
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": [
                { "label": "Percentage", "value": "by_percent" },
                { "label": "Fixed", "value": "by_fixed" },
            ],
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "discount_amount",
            "label": "Discount",
            "type": "decimal",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "sort_order",
            "label": "Priority",
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": "Status",
                "type": "boolean",
                "filterable": true,
            }))
            .closure(|row| {
                json!(if is_truthy(&row["status"]) {
                    "active"
                } else {
                    "inactive"
                })
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "starts_from",
            "label": "Starts From",
            "type": "date",
            "local_time": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": "Created At",
            "type": "datetime",
            "filterable": true,
            "sortable": true,
            "exportable": false,
        })))?;

        Ok(())
    }

    /// Prepare actions.
    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(ActionDefinition {
            index: Some("edit".to_owned()),
            icon: Some(json!("icon-edit")),
            title: Some(Computed::Value(json!("Edit"))),
            method: Some("GET".to_owned()),
            url: Some(Computed::closure(|row| {
                json!(format!(
                    "/rules/{}/edit",
                    app::support::core::config::display(&row["rule_id"])
                ))
            })),
            condition: None,
        });

        grid.add_action(ActionDefinition {
            index: None,
            icon: Some(json!("icon-delete")),
            title: Some(Computed::closure(|row| {
                json!(format!("Delete {}", app::support::core::config::display(&row["name"])))
            })),
            method: Some("DELETE".to_owned()),
            url: Some(Computed::closure(|row| {
                json!(format!(
                    "/rules/{}",
                    app::support::core::config::display(&row["rule_id"])
                ))
            })),
            condition: Some(Computed::closure(|row| json!(row["status"] == json!("inactive")))),
        });

        Ok(())
    }

    /// Prepare mass actions.
    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_mass_action(MassActionDefinition {
            icon: Some("icon-delete".to_owned()),
            title: Some("Delete".to_owned()),
            method: Some("POST".to_owned()),
            url: Some(json!("/rules/mass-delete")),
            options: None,
        });

        grid.add_mass_action(MassActionDefinition {
            icon: None,
            title: Some("Update Status".to_owned()),
            method: Some("POST".to_owned()),
            url: Some(json!("/rules/mass-update")),
            options: Some(vec![
                json!({ "label": "Active", "value": 1 }),
                json!({ "label": "Inactive", "value": 0 }),
            ]),
        });

        Ok(())
    }
}
