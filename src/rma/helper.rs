//! Port of `packages/Webkul/RMA/src/Helpers/Helper.php`.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use laravel::db::{self, Expr, col};
use rusty_register_rma::helper::RemainingQty;
pub use rusty_register_rma::helper::can_refund_after_rma;
use rusty_register_rma::return_period::is_still_returnable;
use serde_json::{Value, json};

use crate::data_grid::GridRow;
use crate::product::data::to_number;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::{php, translator};

/// The RMA helper (`Webkul\RMA\Helpers\Helper`) the storefront's RMA pages resolve from the
/// container. The application binds [`PackageHelper`]; a test swaps in another with `app.swap_as`,
/// as PHP's `$this->mock(Helper::class)` does.
pub trait Helper: Send + Sync {
    /// `getOrderItems($orderId)`: the items of an order a customer may still return, each row with
    /// its order item columns, its `product_id` and its `base_image` path.
    fn get_order_items(&self, order_id: u32) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<Value>>> + Send + '_>>;
}

/// The package's RMA helper.
#[derive(Debug, Default)]
pub struct PackageHelper;

impl Helper for PackageHelper {
    fn get_order_items(&self, order_id: u32) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<Value>>> + Send + '_>> {
        Box::pin(order_items(order_id))
    }
}

/// The helper the application binds, else the package's.
pub async fn helper() -> std::sync::Arc<dyn Helper> {
    match laravel::resolve::<dyn Helper>().await {
        Ok(helper) => std::sync::Arc::from(helper),
        Err(_) => std::sync::Arc::new(PackageHelper),
    }
}

/// A numeric column as PHP's arithmetic reads it.
fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.trim().parse().unwrap_or_default(),
        Value::Bool(flag) => f64::from(u8::from(*flag)),
        _ => 0.0,
    }
}

/// A whole number as JSON shows it, a fraction as a float.
fn number_value(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9e15 {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// `$model->created_at` serialized: ISO 8601 in UTC with microseconds.
fn serialize_date(value: &Value) -> Value {
    let Some(time) = php::parse_date(&display(value)) else {
        return value.clone();
    };

    match time.timestamp().in_tz("UTC") {
        Ok(utc) => json!(utc.strftime("%Y-%m-%dT%H:%M:%S.%6fZ").to_string()),
        Err(_) => value.clone(),
    }
}

/// `getOrderItems($orderId)`.
async fn order_items(order_id: u32) -> laravel::Result<Vec<Value>> {
    let locale = translator::locale();

    let rows = db::table("order_items")
        .select([
            "product_flat.product_id",
            "product_flat.name",
            "product_flat.url_key",
            "product_flat.visible_individually",
            "product_flat.sku",
            "product_flat.type",
            "order_items.price",
            "order_items.base_price",
            "order_items.order_id",
            "order_items.id as order_item_id",
            "order_items.qty_ordered",
            "order_items.qty_canceled",
            "order_items.qty_shipped",
            "order_items.qty_refunded",
            "order_items.qty_invoiced",
            "order_items.created_at",
            "order_items.additional",
            "order_items.rma_return_period",
        ])
        .add_select([Expr::from(db::raw!("MIN(product_images.path)")).alias("base_image")])
        .add_select([
            "orders.status as order_status",
            "orders.id as order_id",
            "products.type as product_type",
            "parent_products.id as parentId",
        ])
        .left_join(
            "product_flat",
            col("order_items.product_id").eq(col("product_flat.product_id")),
        )
        .left_join("products", col("order_items.product_id").eq(col("products.id")))
        .left_join(
            "products as parent_products",
            col("products.parent_id").eq(col("parent_products.id")),
        )
        .left_join(
            "product_images",
            col("product_flat.product_id").eq(col("product_images.product_id")),
        )
        .left_join("orders", col("order_items.order_id").eq(col("orders.id")))
        .filter(col("order_items.order_id").eq(order_id))
        .filter(col("order_items.parent_id").is_null())
        .filter(col("product_flat.locale").eq(locale))
        .filter(db::raw!(
            "order_items.qty_ordered > (order_items.qty_refunded + order_items.qty_canceled)"
        ))
        .group_by([
            "order_items.id",
            "product_flat.product_id",
            "product_flat.name",
            "product_flat.url_key",
            "product_flat.visible_individually",
            "product_flat.sku",
            "product_flat.type",
            "order_items.price",
            "order_items.base_price",
            "order_items.order_id",
            "order_items.qty_ordered",
            "order_items.qty_canceled",
            "order_items.qty_shipped",
            "order_items.qty_refunded",
            "order_items.qty_invoiced",
            "order_items.created_at",
            "order_items.additional",
            "order_items.rma_return_period",
            "orders.status",
            "orders.id",
            "products.type",
            "parent_products.id",
        ])
        .get::<GridRow>()
        .await?;

    let order_item_ids: Vec<u32> = rows
        .iter()
        .filter_map(|row| row.0.get("order_item_id").and_then(Value::as_u64))
        .map(|id| id as u32)
        .collect();

    let mut rma_quantities = HashMap::new();
    for row in db::table("rma_items")
        .select(["order_item_id"])
        .add_select([Expr::from(db::raw!("SUM(quantity)")).alias("total_quantity")])
        .filter(col("order_item_id").is_in(order_item_ids))
        .group_by(["order_item_id"])
        .get::<GridRow>()
        .await?
    {
        rma_quantities.insert(
            display(row.0.get("order_item_id").unwrap_or(&Value::Null)),
            row.0.get("total_quantity").cloned().unwrap_or(Value::Null),
        );
    }

    let today = laravel::now().timestamp();

    let mut items = Vec::new();
    for GridRow(mut row) in rows {
        let Some(return_period) = row.get("rma_return_period").filter(|period| !period.is_null()) else {
            continue;
        };

        let return_window = to_number(return_period).map_or(0, |days| days.trunc() as i64);
        let created_at = php::parse_date(&display(row.get("created_at").unwrap_or(&Value::Null)))
            .map(|time| time.timestamp())
            .unwrap_or(today);

        if !is_still_returnable(created_at, return_window, today) {
            continue;
        }

        let additional = match row.get("additional") {
            Some(Value::String(text)) => serde_json::from_str(text).unwrap_or(Value::Null),
            Some(other) => other.clone(),
            None => Value::Null,
        };

        let rma_quantity = rma_quantities
            .get(&display(row.get("order_item_id").unwrap_or(&Value::Null)))
            .cloned()
            .unwrap_or(json!(0));

        let field = |name: &str| number(row.get(name).unwrap_or(&Value::Null));

        let current_quantity = field("qty_ordered") - number(&rma_quantity);
        let for_return_quantity = field("qty_invoiced") - field("qty_refunded");
        let for_cancel_quantity = field("qty_ordered") - field("qty_invoiced") - field("qty_canceled");

        let created_at = serialize_date(row.get("created_at").unwrap_or(&Value::Null));
        row.insert("created_at".to_owned(), created_at);
        row.insert(
            "attributes".to_owned(),
            match &additional["attributes"] {
                Value::Null => json!(""),
                attributes => attributes.clone(),
            },
        );
        row.insert("additional".to_owned(), additional);
        row.insert("rma_quantity".to_owned(), rma_quantity);
        row.insert("currentQuantity".to_owned(), number_value(current_quantity));
        row.insert("forReturnQuantity".to_owned(), number_value(for_return_quantity));
        row.insert("forCancelQuantity".to_owned(), number_value(for_cancel_quantity));

        items.push(Value::Object(row));
    }

    Ok(items)
}

/// `getRemainingQtyAfterRMA($orderItemId)`: the quantity ordered less what open returns hold,
/// and a note of what they hold.
pub async fn remaining_qty_after_rma(order_item_id: u32) -> laravel::Result<(i64, String)> {
    let Some(RemainingQty { remaining, in_returns }) =
        rusty_register_rma::helper::remaining_qty_after_rma(order_item_id).await?
    else {
        return Ok((
            0,
            trans("admin::app.sales.rma.invoice.create.order-item-not-found", &[]),
        ));
    };

    let message = if in_returns > 0 {
        trans(
            "admin::app.sales.rma.invoice.create.rma-created-message",
            &[("qty", &in_returns.to_string())],
        )
    } else {
        String::new()
    };

    Ok((remaining, message))
}
