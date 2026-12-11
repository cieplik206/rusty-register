//! `Webkul\Shop\Http\Controllers\API\CartController`: the shopper's cart.

use std::collections::BTreeMap;

use laravel::db::{self, col};
use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::super::{boolean, input, int, json, json_resource, json_resource_with_status};
use super::onepage;
use crate::checkout::cart::{UnsavedCartAddress, buy_now_token};
use crate::http::cart::cart;
use crate::http::validation::validate;
use crate::models::cart_rule::{CartRule, CartRuleCoupon};
use crate::models::product::Product;
use crate::product::customizable_files;
use crate::product::type_instance::InsufficientProductInventory;
use crate::shipping;
use crate::shop::resources::cart::{cart_resource, cart_resource_with};
use crate::shop::resources::product_resource;
use crate::support::core::{self, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;

/// The cart as `new CartResource($cart)` renders it, `null` without one.
async fn cart_data() -> laravel::Result<Value> {
    match cart().await.get_cart().await? {
        Some(model) => cart_resource(&model).await,
        None => Ok(Value::Null),
    }
}

/// `shop.api.checkout.cart.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    let cart = cart().await;

    if cart.get_cart().await?.is_none() {
        return Ok(json_resource(json!({ "data": null })));
    }

    cart.collect_totals().await?;

    let mut response = json!({ "data": cart_data().await? });

    if session.has("info") {
        response["message"] = json!(session.get::<Value>("info"));
    }

    Ok(json_resource(response))
}

/// The files posted for the product's customizable options (`customizable_options[<id>][]`).
#[laravel::input]
#[validate(anyone)]
struct CustomizableOptionFiles {
    customizable_options: Option<BTreeMap<String, Vec<UploadedFile>>>,
}

/// `request()->file('customizable_options')`: the first file posted for each option, by its id.
async fn customizable_option_files(mut request: Request) -> laravel::Result<customizable_files::Uploads> {
    let multipart = request
        .header("content-type")
        .is_some_and(|content_type| content_type.starts_with("multipart/form-data"));

    if !multipart {
        return Ok(customizable_files::Uploads::new());
    }

    // Only the files are kept, so the values posted beside them don't have to decode as files.
    request.transform_input(Map::clear);

    let files = request.validate::<CustomizableOptionFiles>().await?;

    Ok(files
        .customizable_options
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(option_id, files)| Some((option_id.parse().ok()?, files.into_iter().next()?)))
        .collect())
}

/// `shop.api.checkout.cart.store`.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let uploads = customizable_option_files(request).await?;

    let mut input = input();

    // `request()->all()` carries each upload where it was posted, which a cart item's JSON
    // keeps as `{}`.
    for option_id in uploads.keys() {
        let requested = input
            .as_object_mut()
            .expect("the input is an object")
            .entry("customizable_options")
            .or_insert_with(|| json!({}));

        if let Value::Object(requested) = requested {
            requested.insert(option_id.to_string(), json!([{}]));
        }
    }

    validate(
        &input,
        &[
            ("product_id", "required|integer|exists:products,id"),
            ("is_buy_now", "integer|in:0,1"),
            ("quantity", "integer|min:1"),
            ("qty", "array"),
            ("qty.*", "integer|min:0"),
            ("bundle_option_qty", "array"),
            ("bundle_option_qty.*", "integer|min:1"),
        ],
    )
    .await?;

    let product_id = int(&input["product_id"]);
    let product = Product::find_or_fail(product_id as u32).await?;

    let is_buy_now = boolean(&input, "is_buy_now");

    match customizable_files::scope(uploads, add(&product, &input, is_buy_now)).await {
        Ok(response) => Ok(response),
        Err(error) if error.downcast_ref::<InsufficientProductInventory>().is_some() => {
            Ok(json(StatusCode::BAD_REQUEST, json!({ "message": error.to_string() })))
        }
        Err(error) => {
            let url_key = core::config::display(&product.attribute_value("url_key").await?);

            Ok(json(
                StatusCode::BAD_REQUEST,
                json!({
                    "redirect_uri": routes::url("shop.product_or_category.index", vec![url_key.into()])?,
                    "message": error_message(&error),
                }),
            ))
        }
    }
}

/// The `try` of `store`.
async fn add(product: &Product, input: &Value, is_buy_now: bool) -> laravel::Result<Response> {
    if !is_truthy(&product.attribute_value("status").await?) {
        return Err(laravel::Error::msg(trans("shop::app.checkout.cart.inactive-add", &[])));
    }

    let cart = cart().await;

    if is_buy_now {
        let model = cart.create_buy_now_cart(product, input.clone()).await?;

        return Ok(json_resource(json!({
            "data": cart_resource(&model).await?,
            "message": trans("shop::app.checkout.cart.item-add-to-cart", &[]),
            "redirect": routes::url(
                "shop.checkout.onepage.index",
                vec![routes::Param::Named("buy_now".into(), buy_now_token(model.id)?)],
            )?,
        })));
    }

    let model = cart.add_product(product, input.clone()).await?;

    Ok(json_resource(json!({
        "data": cart_resource(&model).await?,
        "message": trans("shop::app.checkout.cart.item-add-to-cart", &[]),
    })))
}

/// `$exception->getMessage()`.
fn error_message(error: &laravel::Error) -> String {
    error.to_string()
}

/// `shop.api.checkout.cart.destroy`.
pub async fn destroy() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("cart_item_id", "required|exists:cart_items,id")]).await?;

    let cart = cart().await;
    cart.remove_item(int(&input["cart_item_id"]) as u32).await?;
    cart.collect_totals().await?;

    Ok(json_resource(json!({
        "data": cart_data().await?,
        "message": trans("shop::app.checkout.cart.success-remove", &[]),
    })))
}

/// `shop.api.checkout.cart.destroy_selected`.
pub async fn destroy_selected() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("ids", "required|array"), ("ids.*", "integer|distinct")]).await?;

    let cart = cart().await;
    for id in values(&input["ids"]) {
        cart.remove_item(int(id) as u32).await?;
    }
    cart.collect_totals().await?;

    Ok(json_resource(json!({
        "data": cart_data().await?,
        "message": trans("shop::app.checkout.cart.index.remove-selected-success", &[]),
    })))
}

/// `shop.api.checkout.cart.move_to_wishlist`.
pub async fn move_to_wishlist() -> laravel::Result<Response> {
    let core = core::load().await?;
    if !is_truthy(&core.config_data("customer.settings.wishlist.wishlist_option")) {
        return Err(laravel::abort_with(403, trans("shop::app.errors.403.title", &[])));
    }

    let input = input();

    validate(
        &input,
        &[
            ("ids", "required|array"),
            ("ids.*", "integer"),
            ("qty", "required|array"),
            ("qty.*", "integer|min:1"),
        ],
    )
    .await?;

    let cart = cart().await;
    for (index, id) in entries(&input["ids"]) {
        let qty = match &input["qty"] {
            Value::Array(items) => index.parse::<usize>().ok().and_then(|index| items.get(index)),
            Value::Object(map) => map.get(&index),
            _ => None,
        }
        .map_or(0, int);

        cart.move_to_wishlist(int(id) as u32, qty.max(0) as u32).await?;
    }
    cart.collect_totals().await?;

    Ok(json_resource(json!({
        "data": cart_data().await?,
        "message": trans("shop::app.checkout.cart.index.move-to-wishlist-success", &[]),
    })))
}

/// `shop.api.checkout.cart.update`.
pub async fn update() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("qty", "present|array"), ("qty.*", "required|integer|min:0")]).await?;

    let cart = cart().await;

    let updated = async {
        cart.update_items(input.clone()).await?;
        cart.collect_totals().await?;

        let model = cart.get_cart().await?;
        let data = match model {
            Some(model) => cart_resource(&model).await?,
            None => Value::Null,
        };

        laravel::Result::Ok(data)
    }
    .await;

    match updated {
        Ok(data) => Ok(json_resource(json!({
            "data": data,
            "message": trans("shop::app.checkout.cart.index.quantity-update", &[]),
        }))),
        Err(error) => Ok(json_resource(json!({ "message": error_message(&error) }))),
    }
}

/// `shop.api.checkout.cart.coupon.apply`.
pub async fn store_coupon() -> laravel::Result<Response> {
    let input = input();

    validate(&input, &[("code", "required")]).await?;

    let code = core::config::display(&input["code"]);

    match apply_coupon(&code).await {
        Ok(response) => Ok(response),
        Err(_) => Ok(json_resource_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({
                "data": cart_data().await?,
                "message": trans("shop::app.checkout.coupon.error", &[]),
            }),
        )),
    }
}

/// The `try` of `storeCoupon`.
async fn apply_coupon(code: &str) -> laravel::Result<Response> {
    let unprocessable = async |message: &str| -> laravel::Result<Response> {
        Ok(json_resource_with_status(
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({ "data": cart_data().await?, "message": trans(message, &[]) }),
        ))
    };

    let Some(coupon) = CartRuleCoupon::query()
        .filter(CartRuleCoupon::code.eq(code))
        .first()
        .await?
    else {
        return unprocessable("shop::app.checkout.coupon.invalid").await;
    };

    let coupon_code = coupon.code.clone().unwrap_or_default();

    if CartRule::find(coupon.cart_rule_id)
        .await?
        .is_some_and(|rule| rule.status)
    {
        let cart = cart().await;

        let applied = |model: Option<crate::models::checkout::Cart>| {
            model.and_then(|model| model.coupon_code) == Some(coupon_code.clone())
        };

        if applied(cart.get_cart().await?) {
            return unprocessable("shop::app.checkout.coupon.already-applied").await;
        }

        cart.set_coupon_code(Some(&coupon_code)).await?.collect_totals().await?;

        if applied(cart.get_cart().await?) {
            return Ok(json_resource(json!({
                "data": cart_data().await?,
                "message": trans("shop::app.checkout.coupon.success-apply", &[]),
            })));
        }
    }

    unprocessable("shop::app.checkout.coupon.apply-issue").await
}

/// `shop.api.checkout.cart.coupon.remove`.
pub async fn destroy_coupon() -> laravel::Result<Response> {
    cart().await.remove_coupon_code().await?.collect_totals().await?;

    Ok(json_resource(json!({
        "data": cart_data().await?,
        "message": trans("shop::app.checkout.coupon.remove", &[]),
    })))
}

/// `shop.api.checkout.cart.estimate_shipping`: the cart totalled, and the carriers' rates quoted,
/// for a destination set on the cart without saving it, the chosen method kept when it is given.
pub async fn estimate_shipping_methods() -> laravel::Result<Response> {
    let input = input();

    validate(
        &input,
        &[
            ("country", "required"),
            ("state", "required"),
            ("postcode", "required"),
            ("shipping_method", "sometimes|required"),
        ],
    )
    .await?;

    let cart = cart().await;

    let Some(model) = cart.get_cart().await? else {
        return Err(laravel::Error::msg("Attempt to read property \"id\" on null"));
    };

    let address = UnsavedCartAddress {
        cart_id: model.id,
        country: Some(core::config::display(&input["country"])),
        state: Some(core::config::display(&input["state"])),
        postcode: Some(core::config::display(&input["postcode"])),
    };

    cart.set_cart(model).await?;
    cart.set_unsaved_address(address.clone());

    if input.get("shipping_method").is_some() {
        cart.save_shipping_method(&core::config::display(&input["shipping_method"]))
            .await?;
    }

    cart.collect_totals().await?;

    let Some(model) = cart.get_cart().await? else {
        return Err(laravel::Error::msg("Call to a member function setRelation() on null"));
    };

    cart.set_unsaved_address(address.clone());

    let cart_resource = cart_resource_with(&model, Some(&address)).await?;

    let shipping_methods = match shipping::collect_rates(&cart).await? {
        Some(rates) => match onepage::shipping_methods(&rates).await? {
            Value::Object(methods) => methods.into_iter().map(|(_, method)| method).collect(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    };

    Ok(json_resource(json!({
        "data": {
            "cart": cart_resource,
            "shipping_methods": shipping_methods,
        },
    })))
}

/// `shop.api.checkout.cart.cross_sell.index`.
pub async fn cross_sell_products() -> laravel::Result<Response> {
    let Some(model) = cart().await.get_cart().await? else {
        return Ok(json_resource(json!({ "data": [] })));
    };

    let product_ids: Vec<u32> = model.items().get().await?.iter().map(|item| item.product_id).collect();

    let mut cross_sell_ids: Vec<u32> = Vec::new();
    for product_id in &product_ids {
        let ids: Vec<u32> = db::table("product_cross_sells")
            .filter(col("parent_id").eq(*product_id))
            .pluck("child_id")
            .await?;
        for id in ids {
            if !cross_sell_ids.contains(&id) && !product_ids.contains(&id) {
                cross_sell_ids.push(id);
            }
        }
    }

    let core = core::load().await?;
    let limit = int(&core.config_data("catalog.products.cart_view_page.no_of_cross_sells_products"));

    let mut query = Product::query().filter(Product::id.is_in(cross_sell_ids));
    if limit > 0 {
        query = query.limit(limit as u64);
    }
    let products = query.get().await?;

    let customer_id = crate::customer::current_customer().await.map(|customer| customer.id);
    let mut data = Vec::new();
    for product in &products {
        data.push(product_resource(product, customer_id).await?);
    }

    Ok(json_resource(json!({ "data": data })))
}

/// The values of a PHP array: a JSON list or object.
fn values(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    }
}

/// The keys and values of a PHP array.
fn entries(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
        _ => Vec::new(),
    }
}
