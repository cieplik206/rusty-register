//! Port of `Webkul\Admin\Http\Controllers\Customers\Customer\OrderController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::admin::catalog::products::product_resource;
use crate::models::product::Product;
use crate::models::sales::OrderItem;

/// `admin.customers.customers.orders.recent_items`: the latest order item of each product the
/// customer ordered, five at most, the most recent orders first, as `OrderItemResource`s.
pub async fn recent_items(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let latest_per_product: Vec<u64> = db::table("order_items")
        .left_join("orders", col("order_items.order_id").eq(col("orders.id")))
        .filter(col("order_items.parent_id").is_null())
        .filter(col("orders.customer_id").eq(id))
        .group_by(["order_items.product_id"])
        .pluck(db::raw!("MAX(order_items.id)"))
        .await?;

    let mut data = Vec::new();

    if latest_per_product.is_empty() {
        return Ok(Json(json!({ "data": data })));
    }

    let ids: Vec<u64> = db::table("order_items")
        .left_join("orders", col("order_items.order_id").eq(col("orders.id")))
        .filter(col("order_items.parent_id").is_null())
        .filter(col("orders.customer_id").eq(id))
        .filter(col("order_items.id").is_in(latest_per_product))
        .order_by(col("orders.created_at").desc())
        .limit(5)
        .pluck("order_items.id")
        .await?;

    for item_id in ids {
        let Some(item) = OrderItem::find(u32::try_from(item_id).unwrap_or_default()).await? else {
            continue;
        };

        let product = match item.product_id {
            Some(product_id) => match Product::find(product_id).await? {
                Some(product) => product_resource(&product).await?,
                None => Value::Null,
            },
            None => Value::Null,
        };

        data.push(json!({
            "id": item.id,
            "order_id": item.order_id,
            "additional": item.additional.clone().filter(Value::is_object).unwrap_or_else(|| json!({})),
            "product": product,
        }));
    }

    Ok(Json(json!({ "data": data })))
}
