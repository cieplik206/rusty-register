//! Port of `Webkul\Admin\Http\Controllers\Customers\Customer\CompareController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::admin::catalog::products::product_resource;
use crate::models::customer::CompareItem;
use crate::models::product::Product;
use crate::support::translator::trans;

/// `admin.customers.customers.compare.items`: each item as `CompareItemResource`.
pub async fn items(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let mut data = Vec::new();

    for item in CompareItem::query()
        .filter(CompareItem::customer_id.eq(id))
        .get()
        .await?
    {
        let product = match Product::find(item.product_id).await? {
            Some(product) => product_resource(&product).await?,
            None => Value::Null,
        };

        data.push(json!({ "id": item.id, "product": product }));
    }

    Ok(Json(json!({ "data": data })))
}

#[laravel::input]
#[validate(anyone)]
pub struct DestroyItem {
    #[validate(required, exists("compare_items", "id"))]
    item_id: u32,
}

/// `admin.customers.customers.compare.items.delete`.
pub async fn destroy(Valid(form): Valid<DestroyItem>) -> laravel::Result<Json<Value>> {
    db::table("compare_items")
        .filter(col("id").eq(form.item_id))
        .delete()
        .await?;

    Ok(Json(json!({
        "data": { "message": trans("admin::app.customers.customers.view.compare.delete-success", &[]) },
    })))
}
