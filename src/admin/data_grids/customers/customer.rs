//! Port of `Webkul\Admin\DataGrids\Customers\CustomerDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::{mass_action, route_action};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState, MassActionDefinition};
use crate::models::customer::CustomerGroup;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{acl, core, routes};

const FULL_NAME: &str = "CONCAT(customers.first_name, ' ', customers.last_name)";

/// The grid, with the customer groups its `group` filter offers.
#[derive(Debug, Default)]
pub struct CustomerDataGrid {
    groups: Vec<String>,
}

impl CustomerDataGrid {
    pub async fn data_grid() -> laravel::Result<DataGrid> {
        let groups = CustomerGroup::query()
            .get()
            .await?
            .into_iter()
            .map(|group| group.name)
            .collect();

        Ok(DataGrid::new(Self { groups }))
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.customers.customers.index.datagrid.{key}"), &[])
}

impl Grid for CustomerDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\CustomerDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "customer_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("customers")
            .left_join(
                "addresses",
                col("customers.id").eq(col("addresses.customer_id")) & col("addresses.address_type").eq("customer"),
            )
            .left_join("orders", col("customers.id").eq(col("orders.customer_id")))
            .left_join(
                "customer_groups",
                col("customers.customer_group_id").eq(col("customer_groups.id")),
            )
            .select([
                "customers.id as customer_id",
                "customers.email",
                "customers.phone",
                "customers.gender",
                "customers.status",
                "customers.is_suspended",
                "customer_groups.name as group",
                "customers.channel_id",
            ])
            .add_select([
                db::raw!("COUNT(DISTINCT addresses.id) as address_count"),
                db::raw!("COUNT(DISTINCT orders.id) as order_count"),
                db::raw!("CONCAT(customers.first_name, ' ', customers.last_name) as full_name"),
            ])
            .group_by([
                "customers.id",
                "customers.email",
                "customers.phone",
                "customers.gender",
                "customers.status",
                "customers.is_suspended",
                "customer_groups.name",
                "customers.channel_id",
                "customers.first_name",
                "customers.last_name",
            ]);

        grid.add_filter("channel_id", "customers.channel_id");
        grid.add_filter("customer_id", "customers.id");
        grid.add_filter("email", "customers.email");
        grid.add_filter("full_name", FULL_NAME);
        grid.add_filter("group", "customer_groups.name");
        grid.add_filter("phone", "customers.phone");
        grid.add_filter("status", "customers.status");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        let core = core::current();
        let channels: Vec<Value> = core
            .all_channels()
            .iter()
            .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.id }))
            .collect();

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "channel_id",
                "label": label("channel"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": channels,
                "sortable": true,
            }))
            .closure(|row| {
                let core = core::current();
                let channel_id = display(&row["channel_id"]);

                match core
                    .all_channels()
                    .iter()
                    .find(|channel| channel.id.to_string() == channel_id)
                {
                    Some(channel) => json!(core.channel_name(channel)),
                    None => json!("-"),
                }
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "full_name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "email",
            "label": label("email"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "phone",
            "label": label("phone"),
            "type": "integer",
            "filterable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "status",
            "label": label("status"),
            "type": "boolean",
            "filterable": true,
            "filterable_options": [
                { "label": label("active"), "value": 1 },
                { "label": label("inactive"), "value": 0 },
            ],
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "gender",
            "label": label("gender"),
            "type": "string",
            "sortable": true,
        })))?;

        let groups: Vec<Value> = self
            .groups
            .iter()
            .map(|name| json!({ "label": name, "value": name }))
            .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "group",
            "label": label("group"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": groups,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "is_suspended",
            "label": label("suspended"),
            "type": "boolean",
            "sortable": true,
        })))?;

        // The `revenue` closure sums the customer's orders: the index handler fills it in for the
        // page's rows, as the closures here run without the database.
        grid.add_column(ColumnDefinition::new(json!({
            "index": "revenue",
            "label": label("revenue"),
            "type": "integer",
            "exportable": false,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "order_count",
            "label": label("order-count"),
            "type": "integer",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "address_count",
            "label": label("address-count"),
            "type": "integer",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(route_action(
            "view",
            "icon-view",
            "admin::app.customers.customers.index.datagrid.view",
            "GET",
            "admin.customers.customers.view",
            "customer_id",
        ));

        grid.add_action(route_action(
            "login_as_customer",
            "icon-exit",
            "admin::app.customers.customers.index.datagrid.login-as-customer",
            "GET",
            "admin.customers.customers.login_as_customer",
            "customer_id",
        ));

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("customers.customers.delete") {
            grid.add_mass_action(MassActionDefinition {
                icon: None,
                ..mass_action(
                    "",
                    "admin::app.customers.customers.index.datagrid.delete",
                    "POST",
                    "admin.customers.customers.mass_delete",
                )
            });
        }

        if acl::has_permission("customers.customers.edit") {
            grid.add_mass_action(MassActionDefinition {
                icon: None,
                title: Some(label("update-status")),
                method: Some("POST".to_owned()),
                url: Some(json!(
                    routes::url("admin.customers.customers.mass_update", vec![]).unwrap_or_default()
                )),
                options: Some(vec![
                    json!({ "label": label("active"), "value": 1 }),
                    json!({ "label": label("inactive"), "value": 0 }),
                ]),
            });
        }

        Ok(())
    }
}
