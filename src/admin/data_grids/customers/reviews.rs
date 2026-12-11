//! Port of `Webkul\Admin\DataGrids\Customers\ReviewDataGrid`.

use laravel::db::{self, Builder, col};
use serde_json::{Value, json};

use crate::admin::data_grids::{mass_action, route_action};
use crate::data_grid::{ColumnDefinition, DataGrid, Grid, GridState, MassActionDefinition};
use crate::support::core::config::display;
use crate::support::translator::{self, trans};
use crate::support::{acl, core, routes};

pub const STATUS_APPROVED: &str = "approved";
pub const STATUS_PENDING: &str = "pending";
pub const STATUS_DISAPPROVED: &str = "disapproved";

#[derive(Debug, Default)]
pub struct ReviewDataGrid;

impl ReviewDataGrid {
    pub fn data_grid() -> DataGrid {
        DataGrid::new(Self)
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.customers.reviews.index.datagrid.{key}"), &[])
}

/// The status filter's options and the rating filter's, which both review grids share.
pub fn status_options() -> Value {
    json!([
        { "label": label("approved"), "value": STATUS_APPROVED },
        { "label": label("pending"), "value": STATUS_PENDING },
        { "label": label("disapproved"), "value": STATUS_DISAPPROVED },
    ])
}

pub fn rating_options() -> Value {
    Value::Array(
        (1..=5)
            .map(|value| json!({ "label": value, "value": value.to_string() }))
            .collect(),
    )
}

/// A review status as a coloured label, its text under `prefix`.
pub fn status_label(status: &str, prefix: &str) -> Value {
    let (class, key) = match status {
        STATUS_APPROVED => ("label-active", "approved"),
        STATUS_PENDING => ("label-pending", "pending"),
        STATUS_DISAPPROVED => ("label-canceled", "disapproved"),
        _ => return Value::Null,
    };

    json!(format!(
        "<p class=\"{class}\">{}</p>",
        trans(&format!("{prefix}.{key}"), &[])
    ))
}

impl Grid for ReviewDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Customers\\ReviewDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "product_review_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let channel = core::current().default_channel_code().unwrap_or_default().to_owned();

        let query = db::table("product_reviews")
            .left_join(
                "product_flat",
                col("product_reviews.product_id").eq(col("product_flat.product_id")),
            )
            .left_join("customers", col("product_reviews.customer_id").eq(col("customers.id")))
            .select([
                "product_reviews.id as product_review_id",
                "product_reviews.title",
                "product_reviews.comment",
                "product_reviews.name as customer_full_name",
                "product_flat.name as product_name",
                "product_reviews.status as product_review_status",
                "product_reviews.rating",
                "product_reviews.created_at",
            ])
            .filter(col("channel").eq(channel))
            .filter(col("locale").eq(translator::locale()));

        grid.add_filter("product_review_id", "product_reviews.id");
        grid.add_filter("product_review_status", "product_reviews.status");
        grid.add_filter("product_name", "product_flat.name");
        grid.add_filter("created_at", "product_reviews.created_at");

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        grid.add_column(ColumnDefinition::new(json!({
            "index": "customer_full_name",
            "label": label("customer-names"),
            "type": "string",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_name",
            "label": label("product"),
            "type": "string",
            "searchable": true,
            "sortable": true,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "product_review_status",
                "label": label("status"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": status_options(),
                "sortable": true,
            }))
            .closure(|row| {
                status_label(
                    &display(&row["product_review_status"]),
                    "admin::app.customers.reviews.index.datagrid",
                )
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "rating",
            "label": label("rating"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": rating_options(),
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_review_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "title",
            "label": label("title"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "comment",
            "label": label("comment"),
            "type": "string",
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
        if acl::has_permission("customers.reviews.edit") {
            grid.add_action(route_action(
                "edit",
                "icon-edit",
                "admin::app.customers.reviews.index.datagrid.edit",
                "GET",
                "admin.customers.customers.review.edit",
                "product_review_id",
            ));
        }

        if acl::has_permission("customers.reviews.delete") {
            grid.add_action(route_action(
                "delete",
                "icon-delete",
                "admin::app.customers.reviews.index.datagrid.delete",
                "DELETE",
                "admin.customers.customers.review.delete",
                "product_review_id",
            ));
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("customers.reviews.delete") {
            grid.add_mass_action(MassActionDefinition {
                icon: None,
                ..mass_action(
                    "",
                    "admin::app.customers.reviews.index.datagrid.delete",
                    "POST",
                    "admin.customers.customers.review.mass_delete",
                )
            });
        }

        if acl::has_permission("customers.reviews.edit") {
            grid.add_mass_action(MassActionDefinition {
                icon: None,
                title: Some(label("update-status")),
                method: Some("POST".to_owned()),
                url: Some(json!(
                    routes::url("admin.customers.customers.review.mass_update", vec![]).unwrap_or_default()
                )),
                options: Some(vec![
                    json!({ "label": label("pending"), "value": STATUS_PENDING }),
                    json!({ "label": label("approved"), "value": STATUS_APPROVED }),
                    json!({ "label": label("disapproved"), "value": STATUS_DISAPPROVED }),
                ]),
            });
        }

        Ok(())
    }
}
