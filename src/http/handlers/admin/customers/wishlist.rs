//! Port of `Webkul\Admin\Http\Controllers\Customers\Customer\WishlistController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::admin::catalog::products::product_resource;
use crate::models::customer::Wishlist;
use crate::models::product::Product;
use crate::support::translator::trans;

/// `admin.customers.customers.wishlist.items`: each item as `WishlistItemResource`.
pub async fn items(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let mut data = Vec::new();

    for item in Wishlist::query().filter(Wishlist::customer_id.eq(id)).get().await? {
        let product = match Product::find(item.product_id).await? {
            Some(product) => product_resource(&product).await?,
            None => Value::Null,
        };

        data.push(json!({
            "id": item.id,
            "additional": item.additional.clone().filter(Value::is_object).unwrap_or_else(|| json!({})),
            "product": product,
        }));
    }

    Ok(Json(json!({ "data": data })))
}

#[laravel::input]
#[validate(anyone)]
pub struct DestroyItem {
    #[validate(required, exists("wishlist_items", "id"))]
    item_id: u32,
}

/// `admin.customers.customers.wishlist.items.delete`.
pub async fn destroy(Valid(form): Valid<DestroyItem>) -> laravel::Result<Json<Value>> {
    db::table("wishlist_items")
        .filter(col("id").eq(form.item_id))
        .delete()
        .await?;

    Ok(Json(json!({
        "data": { "message": trans("admin::app.customers.customers.view.wishlist.delete-success", &[]) },
    })))
}
