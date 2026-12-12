//! Helpers a payment package's own redirect, callback and webhook handlers share with the
//! storefront: holding the cart being paid for, placing and invoicing its order, and returning the
//! shopper to checkout. The core registers no payment route of its own: each package registers
//! its routes, under names of its own.

use std::sync::Arc;

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::Value;

use crate::checkout::cart::Cart as CartFacade;
use crate::http::auth::customer as auth;
use crate::http::cart::cart;
use crate::http::handlers::shop::input;
use crate::models::checkout::Cart as CartModel;
use crate::models::sales::{Invoice, Order, OrderComment, OrderItem};
use crate::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use crate::sales::order_creation;
use crate::sales::transformers::order_resource;
use crate::support::core::config::display;
use crate::support::{core, routes};

/// `session()->flash($key, $message); return redirect()->route($route)`.
pub fn flash_and_redirect(session: &Session, key: &str, message: String, route: &str) -> laravel::Result<Response> {
    session.flash(key, message);
    Ok(routes::redirect(route)?.into_response())
}

/// `redirect()->route('shop.checkout.onepage.index', request()->only('buy_now'))`: a guest who
/// has to sign in sent back to checkout, still on the buy now cart.
pub fn redirect_to_sign_in() -> laravel::Result<Response> {
    let mut params = Vec::new();
    if let Some(buy_now) = input().get("buy_now") {
        params.push(routes::Param::Named("buy_now".into(), display(buy_now)));
    }
    Ok(Redirect::to(routes::url("shop.checkout.onepage.index", params)?).into_response())
}

/// `Cart::requiresSignInToCheckout()` for the visitor of the session.
pub async fn requires_sign_in_to_checkout(session: &Session) -> laravel::Result<bool> {
    cart()
        .await
        .requires_sign_in_to_checkout(auth::check(session).await?)
        .await
}

/// `$this->orderRepository->findOneWhere(['cart_id' => $cartId])`.
pub async fn order_of_cart(cart_id: u32) -> laravel::Result<Option<Order>> {
    Order::query().filter(Order::cart_id.eq(cart_id as i32)).first().await
}

/// The opening of a gateway's `placeOrder`: the cart, while it is active or a buy now cart, held
/// by the request's cart facade in its own currency with its totals collected
/// (`Cart::setCart($cart); core()->setCurrentCurrency(..); Cart::collectTotals(); Cart::getCart()`).
pub async fn collect_cart(cart_id: u32) -> laravel::Result<Option<(Arc<CartFacade>, CartModel)>> {
    let Some(model) = CartModel::find(cart_id).await? else {
        return Ok(None);
    };

    if model.is_active != Some(true) && model.is_buy_now != Some(true) {
        return Ok(None);
    }

    let facade = cart().await;
    let currency = model.cart_currency_code.clone();
    facade.set_cart(model).await?;

    if let Some(currency) = currency {
        core::current().set_current_currency(&currency);
    }

    facade.collect_totals().await?;

    Ok(facade.get_cart().await?.map(|model| (facade, model)))
}

/// `$order = $this->orderRepository->create($data)` from `OrderResource`, its payment keeping the
/// gateway's details, then `update(['status' => 'processing'], $order->id)`.
pub async fn create_processing_order(cart: &CartModel, payment_additional: Value) -> laravel::Result<Order> {
    let mut data = order_resource(cart).await?;
    data["payment"]["additional"] = payment_additional;

    let mut order = order_creation::create(&data).await?;

    update!(order {
        status: Some(Order::STATUS_PROCESSING.to_owned())
    })
    .await?;

    Ok(order)
}

/// `$order->payment->method`.
pub async fn payment_method(order: &Order) -> laravel::Result<Option<String>> {
    Ok(order.payment().first().await?.map(|payment| payment.method))
}

/// `prepareInvoiceData($order)`: every item's quantity still to invoice.
pub async fn prepare_invoice_data(order: &Order) -> laravel::Result<NewInvoice> {
    let items: Vec<OrderItem> = order.items().get().await?;

    Ok(NewInvoice {
        order_id: order.id,
        invoice: NewInvoiceItems {
            items: items.iter().map(|item| (item.id, item.qty_to_invoice())).collect(),
        },
    })
}

/// `$this->invoiceRepository->create($this->prepareInvoiceData($order))`.
pub async fn invoice(order: &Order) -> laravel::Result<Invoice> {
    invoices::create(prepare_invoice_data(order).await?, None, None).await
}

/// `addComment($order, $comment)`: the comment, once; false when the order has it already.
pub async fn add_comment(order: &Order, comment: &str) -> laravel::Result<bool> {
    let exists = OrderComment::query()
        .filter(OrderComment::order_id.eq(order.id))
        .filter(OrderComment::comment.eq(comment))
        .first()
        .await?
        .is_some();

    if exists {
        return Ok(false);
    }

    create!(OrderComment {
        order_id: Some(order.id),
        comment: comment.to_owned(),
        customer_notified: false,
    })
    .await?;

    Ok(true)
}
