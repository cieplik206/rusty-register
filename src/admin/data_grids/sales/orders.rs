//! Port of `Webkul\Admin\DataGrids\Sales\OrderDataGrid`.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::sales::{Order, OrderAddress};
use crate::support::core::config::display;
use crate::support::core::grammar::group_concat;
use crate::support::translator::trans;
use crate::support::{acl, core};

const FULL_NAME: &str = "CONCAT(orders.customer_first_name, ' ', orders.customer_last_name)";

#[derive(Debug, Default)]
pub struct OrderDataGrid;

impl OrderDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.sales.orders.index.datagrid.{key}"), &[])
}

/// The `status` column: the status as a coloured label.
fn status_label(status: &str) -> Value {
    let (class, key) = match status {
        Order::STATUS_PROCESSING => ("label-processing", "processing"),
        Order::STATUS_COMPLETED => ("label-active", "completed"),
        Order::STATUS_CANCELED => ("label-canceled", "canceled"),
        Order::STATUS_CLOSED => ("label-closed", "closed"),
        Order::STATUS_PENDING => ("label-pending", "pending"),
        Order::STATUS_PENDING_PAYMENT => ("label-pending", "pending-payment"),
        Order::STATUS_FRAUD => ("label-canceled", "fraud"),
        _ => return Value::Null,
    };

    json!(format!("<p class=\"{class}\">{}</p>", label(key)))
}

/// The `method` column: the titles of the order's payment methods, each the method's configured
/// title, else the one the order was placed with (`stored`, in the same order), so an order keeps
/// the name of a method whose package is since disabled or removed.
fn payment_titles(methods: &str, stored: &str) -> Value {
    let core = core::current();
    let mut stored = stored.split('|');
    let mut titles: Vec<String> = Vec::new();

    for method in methods.split('|').filter(|method| !method.is_empty()) {
        let title = crate::payment::display_title(&core, method, stored.next());

        if !title.is_empty() && title != "0" && !titles.contains(&title) {
            titles.push(title);
        }
    }

    json!(titles.join(", "))
}

impl Grid for OrderDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Sales\\OrderDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("orders")
            .left_join(
                "addresses as order_address_shipping",
                col("order_address_shipping.order_id").eq(col("orders.id"))
                    & col("order_address_shipping.address_type").eq(OrderAddress::ADDRESS_TYPE_SHIPPING),
            )
            .left_join(
                "addresses as order_address_billing",
                col("order_address_billing.order_id").eq(col("orders.id"))
                    & col("order_address_billing.address_type").eq(OrderAddress::ADDRESS_TYPE_BILLING),
            )
            .left_join("order_payment", col("orders.id").eq(col("order_payment.order_id")))
            .select([
                "orders.id",
                "orders.increment_id",
                "orders.base_grand_total",
                "orders.created_at",
                "channel_name",
                "channel_id",
                "status",
                "customer_email",
                "orders.cart_id as items",
            ])
            .add_select([
                db::raw!(AssertSqlSafe(format!(
                    "{} as method",
                    group_concat("order_payment.method", "|", false, Some("order_payment.id"))
                ))),
                db::raw!(
                    "STRING_AGG(COALESCE(order_payment.method_title, ''), '|' ORDER BY order_payment.id ASC) as method_titles"
                ),
                db::raw!("CONCAT(orders.customer_first_name, ' ', orders.customer_last_name) as full_name"),
                db::raw!(
                    "CONCAT(order_address_billing.city, ', ', order_address_billing.state, ', ', order_address_billing.country) as location"
                ),
            ])
            .group_by([
                "orders.id",
                "orders.increment_id",
                "orders.base_grand_total",
                "orders.created_at",
                "orders.channel_name",
                "orders.channel_id",
                "orders.status",
                "orders.customer_email",
                "orders.cart_id",
                "orders.customer_first_name",
                "orders.customer_last_name",
                "order_address_billing.city",
                "order_address_billing.state",
                "order_address_billing.country",
            ]);

        grid.add_filter("full_name", FULL_NAME);
        grid.add_filter("created_at", "orders.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": label("status"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": label("processing"), "value": Order::STATUS_PROCESSING },
                    { "label": label("completed"), "value": Order::STATUS_COMPLETED },
                    { "label": label("canceled"), "value": Order::STATUS_CANCELED },
                    { "label": label("closed"), "value": Order::STATUS_CLOSED },
                    { "label": label("pending"), "value": Order::STATUS_PENDING },
                    { "label": label("pending-payment"), "value": Order::STATUS_PENDING_PAYMENT },
                    { "label": label("fraud"), "value": Order::STATUS_FRAUD },
                ],
                "sortable": true,
            }))
            .closure(|row| status_label(&display(&row["status"]))),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "base_grand_total",
            "label": label("grand-total"),
            "type": "decimal",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "method",
                "label": label("pay-via"),
                "type": "string",
            }))
            .closure(|row| payment_titles(&display(&row["method"]), &display(&row["method_titles"]))),
        )?;

        let core = core::current();
        let channels: Vec<Value> = core
            .all_channels()
            .iter()
            .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.id }))
            .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "channel_id",
            "label": label("channel-name"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": channels,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "full_name",
            "label": label("customer"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_email",
            "label": label("email"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "location",
            "label": label("location"),
            "type": "string",
        })))?;

        // The `items` closure renders `admin::sales.orders.items`, which loads the order's items:
        // the index handler fills the column in once the page is known, as the closures here run
        // without the database.
        grid.add_column(ColumnDefinition::new(json!({
            "index": "items",
            "label": label("items"),
            "type": "string",
            "exportable": false,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": label("date"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("sales.orders.view") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.sales.orders.index.datagrid.view",
                "GET",
                "admin.sales.orders.view",
                "id",
            ));
        }

        Ok(())
    }
}
