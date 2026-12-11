//! Port of `Webkul\Admin\Http\Controllers\Customers\Customer\CartController`: the inactive cart an
//! admin fills to place an order for the customer.

use laravel::db::col;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::checkout::cart::{Cart, CartSession};
use crate::http::handlers::admin::catalog::products::product_resource;
use crate::models::checkout::{Cart as CartModel, CartItem};
use crate::models::customer::Customer;
use crate::models::product::Product;
use crate::product::types;
use crate::support::translator::trans;
use crate::support::{core, routes};

fn to_f64(amount: &Decimal) -> f64 {
    amount.to_string().parse().unwrap_or_default()
}

/// `admin.customers.customers.cart.store`: an inactive cart for the customer, then the order
/// screen for it.
pub async fn store(session: Session, Params(id): Params<u32>) -> laravel::Result<Redirect> {
    let customer = Customer::find_or_fail(id).await?;

    match Cart::new(CartSession::default(), Some(customer))
        .create_inactive_cart(None)
        .await
    {
        Ok(cart) => Ok(Redirect::to(routes::url(
            "admin.sales.orders.create",
            vec![cart.id.into()],
        )?)),
        Err(error) => {
            session.flash("error", error.to_string());

            Ok(Redirect::back())
        }
    }
}

/// `Webkul\Admin\Http\Resources\CartItemResource`.
async fn cart_item_resource(item: &CartItem) -> laravel::Result<Value> {
    let core = core::current();
    let product = Product::find(item.product_id).await?;

    let options = item
        .additional
        .as_ref()
        .and_then(|additional| additional.get("attributes"))
        .map(|attributes| match attributes {
            Value::Object(attributes) => attributes.values().cloned().collect(),
            Value::Array(attributes) => attributes.clone(),
            _ => Vec::new(),
        })
        .unwrap_or_default();

    Ok(json!({
        "id": item.id,
        "cart_id": item.cart_id,
        "product_id": item.product_id,
        "sku": item.sku,
        "quantity": item.quantity,
        "can_change_qty": product.as_ref().is_some_and(|product| types::show_quantity_box(&product.r#type)),
        "type": item.r#type,
        "name": item.name,
        "price": item.base_price,
        "formatted_price": core.format_base_price(Some(to_f64(&item.base_price))),
        "price_incl_tax": item.base_price_incl_tax,
        "formatted_price_incl_tax": core.format_base_price(Some(to_f64(&item.base_price_incl_tax))),
        "total": item.base_total,
        "formatted_total": core.format_base_price(Some(to_f64(&item.base_total))),
        "total_incl_tax": item.base_total_incl_tax,
        "formatted_total_incl_tax": core.format_base_price(Some(to_f64(&item.base_total_incl_tax))),
        "options": options,
        "additional": item.additional.clone().filter(Value::is_object).unwrap_or_else(|| json!({})),
        "product": match &product {
            Some(product) => product_resource(product).await?,
            None => Value::Null,
        },
    }))
}

/// `admin.customers.customers.cart.items`: the top-level items of the customer's active cart.
pub async fn items(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let cart_ids: Vec<u32> = CartModel::query()
        .filter(col("customer_id").eq(id))
        .filter(col("is_active").eq(true))
        .get()
        .await?
        .into_iter()
        .map(|cart| cart.id)
        .collect();

    let mut data = Vec::new();

    if !cart_ids.is_empty() {
        for item in CartItem::query()
            .filter(CartItem::cart_id.is_in(cart_ids))
            .filter(CartItem::parent_id.is_null())
            .get()
            .await?
        {
            data.push(cart_item_resource(&item).await?);
        }
    }

    Ok(Json(json!({ "data": data })))
}

#[laravel::input]
#[validate(anyone)]
pub struct DestroyItem {
    #[validate(required, exists("cart_items", "id"))]
    item_id: u32,
}

/// `admin.customers.customers.cart.items.delete`: the item leaves its cart, whose totals are
/// collected again.
pub async fn destroy(Valid(form): Valid<DestroyItem>) -> laravel::Result<Json<Value>> {
    let item = CartItem::find_or_fail(form.item_id).await?;
    let cart = CartModel::find_or_fail(item.cart_id).await?;

    let cart_facade = Cart::new(CartSession::default(), None);
    cart_facade.set_cart(cart).await?;
    cart_facade.remove_item(item.id).await?;
    cart_facade.collect_totals().await?;

    Ok(Json(json!({
        "data": { "message": trans("admin::app.customers.customers.view.cart.delete-success", &[]) },
    })))
}
