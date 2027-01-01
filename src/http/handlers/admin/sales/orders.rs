//! Port of `Webkul\Admin\Http\Controllers\Sales\OrderController`: the listing, view, cancel,
//! comment, reorder and search actions.

use laravel::db::col;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::view_data;
use crate::admin::data_grids::sales::orders::OrderDataGrid;
use crate::checkout::cart::{Cart, CartSession};
use crate::data_grid::GridResponse;
use crate::events::{OrderCommentCreated, OrderCommentCreating};
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::customers::addresses::address_resource;
use crate::http::handlers::admin::customers::customer::{customer_data, customer_name};
use crate::http::handlers::admin::sales::cart::cart_resource;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::checkout::{Cart as CartModel, CartAddress, CartPayment};
use crate::models::customer::{Customer, CustomerAddress};
use crate::models::product::Product;
use crate::models::sales::{Order, OrderComment, OrderItem};
use crate::sales::order_creation;
use crate::sales::orders;
use crate::sales::reservations;
use crate::sales::transformers::order_resource_with_payment_data;
use crate::support::core::config::display;
use crate::support::translator::trans;
use crate::support::views::core_object::format_date;
use crate::support::{core, routes};

/// `admin.sales.orders.create`: the page an order is built on from the admin cart, with the
/// customer's addresses.
pub async fn create(Params(cart_id): Params<u32>) -> laravel::Result<Response> {
    let Some(cart) = CartModel::find(cart_id).await? else {
        return Ok(Redirect::to(routes::url("admin.sales.orders.index", vec![])?).into_response());
    };

    let customer = match cart.customer_id {
        Some(customer_id) => Customer::find(customer_id).await?,
        None => None,
    };

    let addresses: Vec<Value> = match &customer {
        Some(customer) => CustomerAddress::query()
            .filter(CustomerAddress::customer_id.eq(customer.id))
            .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
            .get()
            .await?
            .iter()
            .map(address_resource)
            .collect(),
        None => Vec::new(),
    };

    Ok(crate::admin_ui::page(
        "admin.sales.orders.create",
        json!({
            "cart": cart_resource(&cart).await?,
            "customer": match &customer {
                Some(customer) => {
                    let mut data = customer_data(customer)?;
                    data.insert("name".to_owned(), json!(customer_name(customer)));

                    Value::Object(data)
                }
                None => Value::Null,
            },
            "addresses": addresses,
        }),
    )
    .into_response())
}

/// A JSON error answer.
fn refusal(status: StatusCode, message: impl Into<Value>) -> Response {
    (status, Json(json!({ "message": message.into() }))).into_response()
}

/// Port of `OrderController::validateOrder`: why the cart cannot be placed yet, if it cannot.
async fn order_refusal(cart_facade: &Cart, cart: &CartModel) -> laravel::Result<Option<String>> {
    let core = core::current();

    if !cart_facade.have_minimum_order_amount().await? {
        let minimum = core.config_data("sales.order_settings.minimum_order.minimum_order_amount");
        let minimum = display(&minimum).parse::<f64>().unwrap_or_default();

        return Ok(Some(trans(
            "admin::app.sales.orders.create.minimum-order-error",
            &[("amount", core.format_base_price(Some(minimum)).as_str())],
        )));
    }

    let address = async |address_type: &str| {
        CartAddress::query()
            .filter(CartAddress::cart_id.eq(cart.id))
            .filter(CartAddress::address_type.eq(address_type))
            .first()
            .await
    };

    let ships = cart.have_stockable_items().await?;

    if ships && address(CartAddress::ADDRESS_TYPE_SHIPPING).await?.is_none() {
        return Ok(Some(trans(
            "admin::app.sales.orders.create.check-shipping-address",
            &[],
        )));
    }

    if address(CartAddress::ADDRESS_TYPE_BILLING).await?.is_none() {
        return Ok(Some(trans("admin::app.sales.orders.create.check-billing-address", &[])));
    }

    if ships && cart.selected_shipping_rate().await?.is_none() {
        return Ok(Some(trans(
            "admin::app.sales.orders.create.specify-shipping-method",
            &[],
        )));
    }

    if payment_of(cart).await?.is_none() {
        return Ok(Some(trans(
            "admin::app.sales.orders.create.specify-payment-method",
            &[],
        )));
    }

    Ok(None)
}

async fn payment_of(cart: &CartModel) -> laravel::Result<Option<CartPayment>> {
    CartPayment::query()
        .filter(CartPayment::cart_id.eq(cart.id))
        .first()
        .await
}

/// The answer of a placed admin order: its page.
fn placed(session: &Session, order: &Order) -> laravel::Result<Response> {
    session.flash(
        "order",
        trans("admin::app.sales.orders.create.order-placed-success", &[]),
    );

    Ok(Json(json!({
        "data": {
            "redirect": true,
            "redirect_url": routes::url("admin.sales.orders.view", vec![order.id.into()])?,
        },
    }))
    .into_response())
}

/// `admin.sales.orders.store`: the admin cart, paid with a method a package registers as paid
/// offline and available for the cart, becomes an order, once: a repeated submission ends on the
/// order the cart already became.
pub async fn store(session: Session, Params(cart_id): Params<u32>) -> laravel::Result<Response> {
    if let Some(order) = Order::query().filter(Order::cart_id.eq(cart_id as i32)).first().await? {
        return placed(&session, &order);
    }

    let cart = CartModel::find_or_fail(cart_id).await?;

    let cart_facade = Cart::new(CartSession::default(), None);
    cart_facade.set_cart(cart).await?;

    if cart_facade.has_error().await? {
        return Ok(refusal(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans("admin::app.sales.orders.create.error", &[]),
        ));
    }

    cart_facade.collect_totals().await?;

    let Some(cart) = cart_facade.get_cart().await? else {
        return Err(laravel::abort(404));
    };

    if let Some(message) = order_refusal(&cart_facade, &cart).await? {
        return Ok(refusal(StatusCode::BAD_REQUEST, message));
    }

    let method = payment_of(&cart)
        .await?
        .map(|payment| payment.method)
        .unwrap_or_default();

    // Checked again now: only a registered offline method takes a manual order, and only while it
    // is available for the cart.
    if !crate::payment::is_offline_available(&cart_facade, &method).await? {
        return Ok(refusal(
            StatusCode::BAD_REQUEST,
            trans("admin::app.sales.orders.create.payment-not-supported", &[]),
        ));
    }

    let order_data = request_all().get("orderData").cloned().unwrap_or(Value::Null);
    let mut data = order_resource_with_payment_data(&cart, order_data).await?;
    data["origin"] = serde_json::json!("admin");

    // The order and the cart's removal commit together, under the cart's lock: a concurrent
    // submission waits, then finds the order this one placed, whether its cart is gone or not.
    let order = laravel::db::transaction(async |_| {
        let locked = CartModel::query()
            .filter(CartModel::id.eq(cart.id))
            .lock_for_update()
            .first()
            .await?;

        if let Some(order) = Order::query().filter(Order::cart_id.eq(cart.id as i32)).first().await? {
            return Ok(order);
        }

        if locked.is_none() {
            return Err(laravel::abort(404));
        }

        let order = order_creation::create(&data).await?;

        cart_facade.remove_cart(&cart).await?;

        Ok(order)
    })
    .await;

    match order {
        Ok(order) => placed(&session, &order),
        Err(error) => match error.downcast_ref::<reservations::Refused>() {
            Some(refused) => Ok(refusal(StatusCode::BAD_REQUEST, refused.reason.message())),
            None => Err(error),
        },
    }
}

/// `admin.sales.orders.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if !request.ajax() {
        return Ok(crate::admin_ui::page("admin.sales.orders.index", json!({})).into_response());
    }

    let mut grid = OrderDataGrid::data_grid();
    let input = Value::Object(core::current().request().input.clone());

    let GridResponse::Json(mut payload) = grid.process(input).await? else {
        return datagrid(OrderDataGrid::data_grid()).await;
    };

    if let Some(records) = payload["records"].as_array_mut() {
        for record in records {
            let id = record["id"].as_u64().unwrap_or_default();
            record["items"] = json!(items_markup(u32::try_from(id).unwrap_or_default()).await?);
        }
    }

    Ok(Json(payload).into_response())
}

/// The `items` column: `admin::sales.orders.items` rendered for the order.
async fn items_markup(order_id: u32) -> laravel::Result<String> {
    let mut items = Vec::new();

    for item in OrderItem::query()
        .filter(OrderItem::order_id.eq(order_id))
        .filter(OrderItem::parent_id.is_null())
        .get()
        .await?
    {
        let mut data = match serde_json::to_value(&item)? {
            Value::Object(data) => data,
            _ => Map::new(),
        };
        data.insert("product".to_owned(), view_data::product_data(item.product_id).await?);
        items.push(Value::Object(data));
    }

    Ok(view(
        "admin.sales.orders.items",
        json!({ "order": { "id": order_id, "items": items } }),
    )
    .render()?
    .into_string())
}

/// `admin.sales.orders.view`.
pub async fn show(Params(id): Params<u32>) -> laravel::Result<Response> {
    let order = Order::find_or_fail(id).await?;

    view_data::load_countries().await?;
    view_data::load_guest_customer_group().await?;

    Ok(crate::admin_ui::page(
        "admin.sales.orders.view",
        json!({
            "order": view_data::order_data(&order).await?,
            // What packages add at `admin.order.details.payment`, resolved for this order and admin.
            "sections": crate::admin_ui::order_payment_sections(&order).await?,
        }),
    )
    .into_response())
}

/// `admin.sales.orders.reorder`: an inactive cart for the order's customer holding its items, but
/// for bookings.
pub async fn reorder(session: Session, Params(id): Params<u32>) -> laravel::Result<Redirect> {
    let order = Order::find_or_fail(id).await?;

    let customer = match order.customer_id {
        Some(customer_id) => Customer::find(customer_id).await?,
        None => None,
    };

    let Some(customer) = customer else {
        session.flash(
            "error",
            trans("admin::app.sales.orders.view.reorder-customer-missing", &[]),
        );

        return Ok(Redirect::to(routes::url("admin.sales.orders.view", vec![id.into()])?));
    };

    let cart_facade = Cart::new(CartSession::default(), Some(customer));
    let cart = cart_facade.create_inactive_cart(None).await?;

    let mut skipped_booking = false;

    for item in OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .get()
        .await?
    {
        if item.r#type.as_deref() == Some("booking") {
            skipped_booking = true;

            continue;
        }

        let product = match item.product_id {
            Some(product_id) => Product::find(product_id).await?,
            None => None,
        };

        if let Some(product) = product {
            let _ = cart_facade
                .add_product(&product, item.additional.clone().unwrap_or_else(|| json!({})))
                .await;
        }
    }

    if skipped_booking {
        session.flash(
            "info",
            trans("admin::app.sales.orders.view.reorder-booking-skipped", &[]),
        );
    }

    Ok(Redirect::to(routes::url(
        "admin.sales.orders.create",
        vec![cart.id.into()],
    )?))
}

/// `admin.sales.orders.cancel`.
pub async fn cancel(session: Session, Params(id): Params<u32>) -> laravel::Result<Redirect> {
    let order = Order::find_or_fail(id).await?;

    if orders::cancel_forced(&order, true).await? {
        session.flash("success", trans("admin::app.sales.orders.view.cancel-success", &[]));
    } else {
        session.flash("error", trans("admin::app.sales.orders.view.cancel-error", &[]));
    }

    Ok(Redirect::to(routes::url("admin.sales.orders.view", vec![id.into()])?))
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreComment {
    #[validate(required)]
    comment: String,
    customer_notified: Option<Value>,
}

/// `admin.sales.orders.comment`.
pub async fn comment(
    session: Session,
    Params(id): Params<u32>,
    Valid(form): Valid<StoreComment>,
) -> laravel::Result<Redirect> {
    let customer_notified = form
        .customer_notified
        .as_ref()
        .is_some_and(crate::support::core::config::is_truthy);

    OrderCommentCreating.dispatch().await?;

    let comment = create!(OrderComment {
        order_id: id,
        comment: form.comment,
        customer_notified: customer_notified,
    })
    .await?;

    OrderCommentCreated { comment }.dispatch().await?;

    session.flash("success", trans("admin::app.sales.orders.view.comment-success", &[]));

    Ok(Redirect::to(routes::url("admin.sales.orders.view", vec![id.into()])?))
}

/// `admin.sales.orders.search`: ten orders a page whose customer, status or increment id matches
/// the query, newest first, as `LengthAwarePaginator::toArray()`.
pub async fn search() -> laravel::Result<Json<Value>> {
    let input = request_all();
    let query = routes::urldecode(&display(input.get("query").unwrap_or(&Value::Null)));
    let like = format!("%{query}%");

    let matches = || {
        Order::query().filter(
            col("customer_email").like(like.clone())
                | col("status").like(like.clone())
                | col("customer_first_name").like(like.clone())
                | col("customer_last_name").like(like.clone())
                | col("increment_id").eq(display(input.get("query").unwrap_or(&Value::Null))),
        )
    };

    let per_page = 10_u64;
    let current_page = input
        .get("page")
        .and_then(|page| display(page).parse::<u64>().ok())
        .filter(|page| *page > 0)
        .unwrap_or(1);

    let total = matches().count().await?;
    let orders = matches()
        .order_by(Order::created_at.desc())
        .offset((current_page - 1) * per_page)
        .limit(per_page)
        .get()
        .await?;

    let core = core::current();
    let mut data = Vec::with_capacity(orders.len());

    for order in &orders {
        let mut row = match serde_json::to_value(order)? {
            Value::Object(row) => row,
            _ => Map::new(),
        };

        let created_at = order.created_at.map(|created_at| created_at.to_string());
        row.insert(
            "formatted_created_at".to_owned(),
            format_date(&core, created_at.as_deref(), Some("d M Y")).into(),
        );
        row.insert("status_label".to_owned(), order.status_label().into());
        row.insert("customer_full_name".to_owned(), order.customer_full_name().into());

        data.push(Value::Object(row));
    }

    let last_page = total.div_ceil(per_page).max(1);
    let from = if data.is_empty() {
        Value::Null
    } else {
        json!((current_page - 1) * per_page + 1)
    };
    let to = if data.is_empty() {
        Value::Null
    } else {
        json!((current_page - 1) * per_page + data.len() as u64)
    };

    Ok(Json(json!({
        "current_page": current_page,
        "data": data,
        "from": from,
        "last_page": last_page,
        "per_page": per_page,
        "to": to,
        "total": total,
    })))
}
