//! Port of `Webkul\Admin\DataGrids\Marketing\Promotions\CartRuleCouponDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::json;

use crate::admin::data_grids::marketing::{mass_action, unnamed_action};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::support::translator::trans;

/// The coupons of the cart rule `request('id')` names.
#[derive(Debug, Default)]
pub struct CartRuleCouponDataGrid {
    cart_rule_id: u32,
}

impl CartRuleCouponDataGrid {
    pub fn data_grid(cart_rule_id: u32) -> DataGrid {
        DataGrid::new(Self { cart_rule_id })
    }
}

fn label(key: &str) -> String {
    trans(
        &format!("admin::app.marketing.promotions.cart-rules-coupons.datagrid.{key}"),
        &[],
    )
}

impl Grid for CartRuleCouponDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Marketing\\Promotions\\CartRuleCouponDataGrid"
    }

    fn prepare_query_builder(&self, _grid: &mut GridState) -> Builder {
        db::table("cart_rule_coupons")
            .select(["id", "code", "created_at", "expired_at", "times_used"])
            .filter(col("cart_rule_coupons.cart_rule_id").eq(self.cart_rule_id))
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
            "index": "code",
            "label": label("coupon-code"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "times_used",
            "label": label("times-used"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        for (index, key) in [("created_at", "created-date"), ("expired_at", "expiration-date")] {
            grid.add_column(ColumnDefinition::new(json!({
                "index": index,
                "label": label(key),
                "type": "datetime",
                "filterable": true,
                "filterable_type": "datetime_range",
                "local_time": index == "expired_at",
                "sortable": true,
            })))?;
        }

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(unnamed_action(
            "icon-delete",
            "admin::app.marketing.promotions.cart-rules-coupons.datagrid.delete",
            "DELETE",
            "admin.marketing.promotions.cart_rules.coupons.delete",
            "id",
        ));

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_mass_action(mass_action(
            "admin::app.marketing.promotions.cart-rules-coupons.datagrid.delete",
            "POST",
            "admin.marketing.promotions.cart_rules.coupons.mass_delete",
        ));

        Ok(())
    }
}
