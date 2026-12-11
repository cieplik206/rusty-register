//! `Webkul\Shop\Http\Controllers\API\WishlistController`: the signed-in customer's wishlist.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::{input, int, json_resource};
use crate::customer::events::{
    WishlistDeletedAll, WishlistDeletingAll, WishlistItemCreated, WishlistItemCreating, WishlistItemDeleted,
    WishlistItemDeleting, WishlistItemMovedToCart, WishlistItemMovingToCart,
};
use crate::http::cart::cart;
use crate::http::handlers::shop::customers::signed_in_customer;
use crate::http::validation::validate;
use crate::models::customer::{Customer, Wishlist};
use crate::models::product::Product;
use crate::product::data::Loader;
use crate::shop::resources::cart::cart_resource;
use crate::shop::resources::product_resource;
use crate::support::core::{self, config::display};
use crate::support::translator::trans;
use crate::support::{php, routes};

/// Port of `WishlistResource::formatAdditionalAttributes`: the options the item was wished with,
/// a file option carrying its file's name and url.
async fn wishlist_options(item: &Wishlist) -> laravel::Result<Value> {
    let mut additional = match item.additional.clone() {
        Some(Value::Object(additional)) => additional,
        Some(Value::Array(additional)) if !additional.is_empty() => {
            return Ok(Value::Array(additional));
        }
        _ => return Ok(json!([])),
    };

    let attributes = match additional.get_mut("attributes") {
        Some(Value::Object(attributes)) if !attributes.is_empty() => attributes.values_mut().collect::<Vec<_>>(),
        Some(Value::Array(attributes)) if !attributes.is_empty() => attributes.iter_mut().collect(),
        _ => Vec::new(),
    };

    for attribute in attributes {
        if attribute.get("attribute_type").map(display).as_deref() != Some("file") {
            continue;
        }

        let option_label = display(&attribute["option_label"]);

        attribute["file_name"] = json!(php::basename(&option_label));
        attribute["file_url"] = json!(laravel::storage::url(&option_label).await?);
    }

    Ok(Value::Object(additional))
}

/// Port of `WishlistResource::collection($items)`.
async fn wishlist_resources(items: &[Wishlist], customer: &Customer) -> laravel::Result<Vec<Value>> {
    let mut resources = Vec::with_capacity(items.len());

    for item in items {
        let product = Product::find_or_fail(item.product_id).await?;

        resources.push(json!({
            "id": item.id,
            "product": product_resource(&product, Some(customer.id)).await?,
            "options": wishlist_options(item).await?,
        }));
    }

    Ok(resources)
}

/// The id of the channel the shopper is on.
fn current_channel_id() -> u32 {
    core::current()
        .current_channel()
        .map(|channel| channel.id)
        .unwrap_or_default()
}

/// The customer's wishlist items on the current channel.
async fn channel_items(customer: &Customer) -> laravel::Result<Vec<Wishlist>> {
    Wishlist::query()
        .filter(Wishlist::channel_id.eq(current_channel_id()))
        .filter(Wishlist::customer_id.eq(customer.id))
        .order_by(Wishlist::id)
        .get()
        .await
}

/// Port of `WishlistController::removeInactiveItems`: the items whose product was disabled, off
/// every channel's wishlist of the customer.
async fn remove_inactive_items(customer: &Customer) -> laravel::Result<()> {
    let items = Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer.id))
        .order_by(Wishlist::id)
        .get()
        .await?;

    let mut inactive_product_ids = Vec::new();
    for item in &items {
        let Some(product) = Product::find(item.product_id).await? else {
            continue;
        };

        if !Loader::new().load(&product).await?.flag("status") {
            inactive_product_ids.push(item.product_id);
        }
    }

    Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer.id))
        .filter(Wishlist::product_id.is_in(inactive_product_ids))
        .delete()
        .await?;

    Ok(())
}

/// `shop.api.customers.account.wishlist.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    remove_inactive_items(&customer).await?;

    let items = channel_items(&customer).await?;

    Ok(json_resource(json!(wishlist_resources(&items, &customer).await?)))
}

/// `shop.api.customers.account.wishlist.store`: the product added to the wishlist, or taken off
/// it when it was on it already.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("product_id", "required|integer|exists:products,id")]).await?;

    let product_id = int(&input["product_id"]);

    let Some(product) = Product::find(product_id as u32).await? else {
        return Ok(json_resource(json!({
            "message": trans("shop::app.customers.account.wishlist.product-removed", &[]),
        })));
    };

    let customer = signed_in_customer(&session).await?;
    let channel_id = current_channel_id();

    let existing = Wishlist::query()
        .filter(Wishlist::channel_id.eq(channel_id))
        .filter(Wishlist::product_id.eq(product.id))
        .filter(Wishlist::customer_id.eq(customer.id))
        .first()
        .await?;

    if existing.is_none() {
        WishlistItemCreating { product_id: product.id }.dispatch().await?;

        let item = create!(Wishlist {
            channel_id: channel_id,
            product_id: product.id,
            customer_id: customer.id,
        })
        .await?;

        WishlistItemCreated { item }.dispatch().await?;

        return Ok(json_resource(json!({
            "message": trans("shop::app.customers.account.wishlist.success", &[]),
        })));
    }

    Wishlist::query()
        .filter(Wishlist::product_id.eq(product.id))
        .filter(Wishlist::customer_id.eq(customer.id))
        .delete()
        .await?;

    Ok(json_resource(json!({
        "message": trans("shop::app.customers.account.wishlist.removed", &[]),
    })))
}

/// `shop.api.customers.account.wishlist.move_to_cart`: the item moved to the cart, else the
/// product page to choose its options on.
pub async fn move_to_cart(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("quantity", "nullable|integer|min:1")]).await?;

    let customer = signed_in_customer(&session).await?;

    let Some(item) = Wishlist::query()
        .filter(Wishlist::id.eq(id))
        .filter(Wishlist::customer_id.eq(customer.id))
        .first()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    let quantity = match &input["quantity"] {
        Value::Null => 0,
        quantity => int(quantity).max(0) as u32,
    };

    let moved: laravel::Result<bool> = async {
        WishlistItemMovingToCart { item_id: id }.dispatch().await?;

        let moved = cart().await.move_to_cart(&item, quantity).await?;

        WishlistItemMovedToCart { item_id: id }.dispatch().await?;

        laravel::Result::Ok(moved)
    }
    .await;

    let product_url = async || -> laravel::Result<String> {
        let product = Product::find_or_fail(item.product_id).await?;
        let url_key = display(&product.attribute_value("url_key").await?);

        routes::url("shop.product_or_category.index", vec![url_key.into()])
    };

    match moved {
        Ok(true) => {
            let items = channel_items(&customer).await?;
            let cart = match cart().await.get_cart().await? {
                Some(model) => cart_resource(&model).await?,
                None => Value::Null,
            };

            Ok(json_resource(json!({
                "data": {
                    "wishlist": wishlist_resources(&items, &customer).await?,
                    "cart": cart,
                },
                "message": trans("shop::app.customers.account.wishlist.moved-success", &[]),
            })))
        }
        Ok(false) => Ok(json_resource(json!({
            "redirect": true,
            "data": product_url().await?,
            "message": trans("shop::app.checkout.cart.missing-options", &[]),
        }))),
        Err(error) => Ok(json_resource(json!({
            "redirect": true,
            "data": product_url().await?,
            "message": error.to_string(),
        }))),
    }
}

/// `shop.api.customers.account.wishlist.destroy`: the item off the wishlist, and what is left on
/// it.
pub async fn destroy(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    WishlistItemDeleting { item_id: id }.dispatch().await?;

    let deleted = Wishlist::query()
        .filter(Wishlist::id.eq(id))
        .filter(Wishlist::customer_id.eq(customer.id))
        .delete()
        .await?;

    WishlistItemDeleted { item_id: id }.dispatch().await?;

    if deleted == 0 {
        return Ok(json_resource(json!({
            "message": trans("shop::app.customers.account.wishlist.remove-fail", &[]),
        })));
    }

    let items = channel_items(&customer).await?;

    Ok(json_resource(json!({
        "data": wishlist_resources(&items, &customer).await?,
        "message": trans("shop::app.customers.account.wishlist.removed", &[]),
    })))
}

/// `shop.api.customers.account.wishlist.destroy_all`: the customer's wishlist emptied.
pub async fn destroy_all(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    WishlistDeletingAll.dispatch().await?;

    let deleted = Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer.id))
        .delete()
        .await?;

    WishlistDeletedAll.dispatch().await?;

    if deleted == 0 {
        return Ok(json_resource(json!({
            "message": trans("shop::app.customers.account.wishlist.remove-fail", &[]),
        })));
    }

    Ok(json_resource(json!({
        "message": trans("shop::app.customers.account.wishlist.removed", &[]),
    })))
}
