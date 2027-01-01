//! Port of `Webkul\Admin\DataGrids\Customers\View`: the orders, invoices and reviews tabs of a
//! customer's page, each for the customer of the route.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use super::reviews::{rating_options, status_label as review_status_label, status_options};
use crate::admin::data_grids::route_action;
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState};
use crate::models::sales::{Order, OrderAddress};
use crate::support::core::config::display;
use crate::support::translator::{self, trans};
use crate::support::{acl, core};

/// Port of `View\OrderDataGrid`.
#[derive(Debug, Default)]
pub struct OrderDataGrid {
    customer_id: u32,
}

impl OrderDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn order_label(key: &str) -> String {
    trans(
        &format!("admin::app.customers.customers.view.datagrid.orders.{key}"),
        &[],
    )
}

fn order_status_label(status: &str) -> Value {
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

    json!(format!("<p class=\"{class}\">{}</p>", order_label(key)))
}

impl Grid for OrderDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\View\\OrderDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("orders")
            .left_join(
                "addresses as order_address_billing",
                col("order_address_billing.order_id").eq(col("orders.id"))
                    & col("order_address_billing.address_type").eq(OrderAddress::ADDRESS_TYPE_BILLING),
            )
            .left_join("order_payment", col("orders.id").eq(col("order_payment.order_id")))
            .select([
                "orders.id",
                "orders.increment_id",
                "order_payment.method",
                "order_payment.method_title",
                "orders.base_grand_total",
                "orders.created_at",
                "channel_name",
                "status",
                "order_address_billing.email as customer_email",
                "orders.cart_id as image",
            ])
            .add_select([
                db::raw!("CONCAT(order_address_billing.first_name, ' ', order_address_billing.last_name) as full_name"),
                db::raw!(
                    "CONCAT(order_address_billing.address, ', ', order_address_billing.city, ', ', order_address_billing.state, ', ', order_address_billing.country) as location"
                ),
            ])
            .filter(col("orders.customer_id").eq(self.customer_id));

        grid.add_filter(
            "full_name",
            "CONCAT(orders.customer_first_name, ' ', orders.customer_last_name)",
        );
        grid.add_filter("created_at", "orders.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": order_label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": order_label("status"),
                "type": "string",
                "searchable": true,
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": [
                    { "label": order_label("processing"), "value": Order::STATUS_PROCESSING },
                    { "label": order_label("completed"), "value": Order::STATUS_COMPLETED },
                    { "label": order_label("canceled"), "value": Order::STATUS_CANCELED },
                    { "label": order_label("closed"), "value": Order::STATUS_CLOSED },
                    { "label": order_label("pending"), "value": Order::STATUS_PENDING },
                    { "label": order_label("pending-payment"), "value": Order::STATUS_PENDING_PAYMENT },
                    { "label": order_label("fraud"), "value": Order::STATUS_FRAUD },
                ],
                "sortable": true,
            }))
            .closure(|row| order_status_label(&display(&row["status"]))),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "base_grand_total",
            "label": order_label("grand-total"),
            "type": "decimal",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "method",
                "label": order_label("pay-via"),
                "type": "string",
            }))
            .closure(|row| {
                json!(crate::payment::display_title(
                    &core::current(),
                    &display(&row["method"]),
                    row["method_title"].as_str(),
                ))
            }),
        )?;

        let core = core::current();
        let channels: Vec<Value> = core
            .all_channels()
            .iter()
            .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.id }))
            .collect();

        grid.add_column(ColumnDefinition::new(json!({
            "index": "channel_name",
            "label": order_label("channel-name"),
            "type": "string",
            "searchable": false,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": channels,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "full_name",
            "label": order_label("customer-name"),
            "type": "string",
            "searchable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_email",
            "label": order_label("email"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "location",
            "label": order_label("location"),
            "type": "string",
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": order_label("date"),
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
                "admin::app.customers.customers.view.datagrid.orders.view",
                "GET",
                "admin.sales.orders.view",
                "id",
            ));
        }

        Ok(())
    }
}

/// Port of `View\InvoiceDataGrid`.
#[derive(Debug, Default)]
pub struct InvoiceDataGrid {
    customer_id: u32,
}

impl InvoiceDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn invoice_label(key: &str) -> String {
    trans(
        &format!("admin::app.customers.customers.view.datagrid.invoices.{key}"),
        &[],
    )
}

impl Grid for InvoiceDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\View\\InvoiceDataGrid"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let query = db::table("invoices")
            .left_join("orders", col("invoices.order_id").eq(col("orders.id")))
            .select([
                "invoices.id as id",
                "orders.increment_id as order_id",
                "orders.customer_id as customer_id",
                "invoices.state as state",
                "invoices.base_grand_total as base_grand_total",
                "invoices.created_at as created_at",
            ])
            .filter(col("orders.customer_id").eq(self.customer_id))
            .add_select([db::raw!(
                "CASE WHEN invoices.increment_id IS NOT NULL THEN invoices.increment_id ELSE CAST(invoices.id AS CHAR) END AS increment_id"
            )]);

        grid.add_filter("increment_id", "invoices.increment_id");
        grid.add_filter("created_at", "invoices.created_at");
        grid.add_filter("base_grand_total", "invoices.base_grand_total");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "increment_id",
            "label": invoice_label("increment-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": invoice_label("invoice-date"),
            "type": "date",
            "searchable": true,
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "base_grand_total",
            "label": invoice_label("invoice-amount"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "order_id",
            "label": invoice_label("order-id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_action(route_action(
            "view",
            "icon-view",
            "admin::app.customers.customers.view.datagrid.invoices.view",
            "GET",
            "admin.sales.orders.view",
            "id",
        ));

        Ok(())
    }
}

/// Port of `View\ReviewDataGrid`.
#[derive(Debug, Default)]
pub struct ReviewDataGrid {
    customer_id: u32,
}

impl ReviewDataGrid {
    pub fn data_grid(customer_id: u32) -> DataGrid {
        DataGrid::new(Self { customer_id })
    }
}

fn review_label(key: &str) -> String {
    trans(
        &format!("admin::app.customers.customers.view.datagrid.reviews.{key}"),
        &[],
    )
}

impl Grid for ReviewDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\View\\ReviewDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "product_review_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let channel = core::current().default_channel_code().unwrap_or_default().to_owned();

        let query = db::table("product_reviews")
            .left_join(
                "product_flat",
                col("product_flat.product_id").eq(col("product_reviews.product_id")),
            )
            .select([
                "product_flat.name as product_name",
                "product_reviews.id as product_review_id",
                "product_reviews.status",
                "product_reviews.rating",
                "product_reviews.created_at",
                "product_reviews.title",
                "product_reviews.comment",
                "product_reviews.product_id",
            ])
            .filter(col("customer_id").eq(self.customer_id))
            .filter(col("channel").eq(channel))
            .filter(col("locale").eq(translator::locale()));

        grid.add_filter("product_review_id", "product_reviews.id");
        grid.add_filter("created_at", "product_reviews.created_at");
        grid.add_filter("status", "product_reviews.status");
        grid.add_filter("product_name", "product_flat.name");
        grid.add_filter("product_id", "product_flat.product_id");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_review_id",
            "label": review_label("id"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_name",
            "label": review_label("product-name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "title",
            "label": review_label("title"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "comment",
            "label": review_label("comment"),
            "type": "string",
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_id",
            "label": review_label("product-id"),
            "type": "string",
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "status",
                "label": review_label("status"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": status_options(),
                "sortable": true,
            }))
            .closure(|row| {
                review_status_label(
                    &display(&row["status"]),
                    "admin::app.customers.customers.view.datagrid.reviews",
                )
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "rating",
            "label": review_label("rating"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": rating_options(),
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "created_at",
            "label": review_label("created-at"),
            "type": "date",
            "filterable": true,
            "filterable_type": "date_range",
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.products.edit") {
            grid.add_action(route_action(
                "view",
                "icon-view",
                "admin::app.customers.customers.view.datagrid.reviews.view",
                "GET",
                "admin.catalog.products.edit",
                "product_id",
            ));
        }

        Ok(())
    }
}
