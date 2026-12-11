//! `Webkul\Shop\Http\Controllers\Customer\Account\OrderController`: the customer's orders, listed,
//! shown, put back into the cart, canceled, and their invoices printed.

use crate::support::views::composed as view;
use laravel::prelude::*;
use serde_json::json;

use super::signed_in_customer;
use crate::http::cart::cart;
use crate::http::handlers::admin::settings::datagrid;
use crate::models::product::Product;
use crate::models::sales::{Invoice, Order, OrderItem};
use crate::sales::{invoices, orders};
use crate::shop::data_grids::orders::OrderDataGrid;
use crate::support::core;
use crate::support::routes;
use crate::support::translator::trans;
use crate::support::views::order_data::customer_order_data;

/// `$this->orderRepository->findOneWhere(['customer_id' => .., 'id' => $id])`, else a 404.
async fn customer_order(customer_id: u32, id: u32) -> laravel::Result<Order> {
    Order::query()
        .filter(Order::customer_id.eq(Some(customer_id)))
        .filter(Order::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// `shop.customers.account.orders.index`: the grid's rows for an ajax request, else the page.
pub async fn index(session: Session, request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let customer = signed_in_customer(&session).await?;

        return datagrid(OrderDataGrid::data_grid(customer.id)).await;
    }

    Ok(view("shop.customers.account.orders.index", ()).into_response())
}

/// `shop.customers.account.orders.view`.
pub async fn show(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let order = customer_order(customer.id, id).await?;

    core::current().load_countries().await?;

    Ok(view(
        "shop.customers.account.orders.view",
        json!({ "order": customer_order_data(&order).await? }),
    )
    .into_response())
}

/// `shop.customers.account.orders.reorder`: the order's items back into the cart, bookings
/// aside; an item the cart refuses is left out.
pub async fn reorder(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let order = customer_order(customer.id, id).await?;

    let mut skipped_booking = false;

    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(Some(order.id)))
        .filter(OrderItem::parent_id.is_null())
        .order_by(OrderItem::id)
        .get()
        .await?;

    for item in items {
        if item.r#type.as_deref() == Some("booking") {
            skipped_booking = true;

            continue;
        }

        let product = match item.product_id {
            Some(product_id) => Product::find(product_id).await?,
            None => None,
        };

        if let Some(product) = product {
            let _ = cart()
                .await
                .add_product(&product, item.additional.clone().unwrap_or(json!([])))
                .await;
        }
    }

    if skipped_booking {
        session.flash(
            "info",
            trans("shop::app.customers.account.orders.view.reorder-booking-skipped", &[]),
        );
    }

    Ok(routes::redirect("shop.checkout.cart.index")?.into_response())
}

/// `shop.customers.account.orders.print_invoice`.
pub async fn print_invoice(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let invoice = Invoice::query()
        .filter(Invoice::id.eq(id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;

    match invoice.order_id {
        Some(order_id) => Order::find(order_id).await?,
        None => None,
    }
    .filter(|order| order.customer_id == Some(customer.id))
    .ok_or_else(|| laravel::abort(404))?;

    invoices::download_pdf(&invoice).await
}

/// `shop.customers.account.orders.cancel`.
pub async fn cancel(Params(id): Params<u32>, session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let order = customer_order(customer.id, id).await?;

    let name = trans("shop::app.customers.account.orders.order", &[]);

    if orders::cancel(&order).await? {
        session.flash(
            "success",
            trans(
                "shop::app.customers.account.orders.view.cancel-success",
                &[("name", &name)],
            ),
        );
    } else {
        session.flash(
            "error",
            trans(
                "shop::app.customers.account.orders.view.cancel-error",
                &[("name", &name)],
            ),
        );
    }

    Ok(Redirect::back().into_response())
}
