//! Port of `Webkul\Admin\DataGrids\Marketing\Promotions\CartRuleDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::marketing::unnamed_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::acl;
use crate::support::core::config::is_truthy;
use crate::support::translator::trans;

#[derive(Debug, Default)]
pub struct CartRuleDataGrid;

impl CartRuleDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.promotions.cart-rules.index.datagrid.{key}"),
        &[],
    )
}

/// `$value->{$index} ?? '-'`.
fn or_dash(index: &'static str) -> impl Fn(&crate::data_grid::Row) -> serde_json::Value + Send + Sync + 'static {
    move |row| match row.get(index) {
        None | Some(serde_json::Value::Null) => json!("-"),
        Some(value) => value.clone(),
    }
}

impl Grid for CartRuleDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Promotions\\CartRuleDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        // PHP selects `distinct()` rows; the join on a rule's primary coupon yields one row per
        // rule already, and the builder has no `DISTINCT`.
        let query = db::table("cart_rules")
            .left_join(
                "cart_rule_coupons",
                col("cart_rule_coupons.cart_rule_id").eq(col("cart_rules.id"))
                    & col("cart_rule_coupons.is_primary").eq(true),
            )
            .select([
                "cart_rules.id",
                "name",
                "cart_rule_coupons.code as coupon_code",
                "status",
                "starts_from",
                "ends_till",
                "sort_order",
            ]);

        grid.add_filter("id", "cart_rules.id");
        grid.add_filter("coupon_code", "cart_rule_coupons.code");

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
            "index": "name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "coupon_code",
                "label": label("coupon-code"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "sortable": true,
            }))
            .closure(or_dash("coupon_code")),
        )?;

        for (index, key) in [("starts_from", "start"), ("ends_till", "end")] {
            grid.add_column(
                ColumnDefinition::new(json!({
                    "index": index,
                    "label": label(key),
                    "type": "datetime",
                    "filterable": true,
                    "filterable_type": "datetime_range",
                    "local_time": true,
                    "sortable": true,
                }))
                .closure(or_dash(index)),
            )?;
        }

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "boolean",
                "searchable": true,
                "filterable": true,
                "filterable_options": [
                    { "label": label("active"), "value": 1 },
                    { "label": label("inactive"), "value": 0 },
                ],
                "sortable": true,
            }))
            .closure(|row| {
                // `$value->status == 1`.
                if is_truthy(row.get("status").unwrap_or(&serde_json::Value::Null)) {
                    json!(label("active"))
                } else {
                    json!(label("inactive"))
                }
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "sort_order",
            "label": label("priority"),
            "type": "integer",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        let actions = [
            ("edit", "icon-edit", "GET", "admin.marketing.promotions.cart_rules.edit"),
            ("copy", "icon-copy", "GET", "admin.marketing.promotions.cart_rules.copy"),
            (
                "delete",
                "icon-delete",
                "DELETE",
                "admin.marketing.promotions.cart_rules.delete",
            ),
        ];

        for (permission, icon, method, route) in actions {
            if acl::has_permission(&format!("marketing.promotions.cart_rules.{permission}")) {
                grid.add_action(unnamed_action(
                    icon,
                    &format!("admin::app.marketing.promotions.cart-rules.index.datagrid.{permission}"),
                    method,
                    route,
                    "id",
                ));
            }
        }

        Ok(())
    }
}
