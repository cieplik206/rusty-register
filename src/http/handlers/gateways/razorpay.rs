//! `Webkul\Razorpay\Http\Controllers\RazorpayController`: the drop-in checkout and the
//! payment's return legs.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{flash_and_redirect, payment_method, redirect_to_sign_in, requires_sign_in_to_checkout};
use crate::checkout::cart::buy_now_token;
use crate::http::cart::cart;
use crate::http::handlers::shop::input;
use crate::models::checkout::Cart as CartModel;
use crate::models::sales::{Invoice, Order, OrderItem, OrderTransaction};
use crate::payment::razorpay::RazorpayPayment;
use crate::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use crate::sales::order_creation;
use crate::sales::transformers::order_resource;
use crate::support::core::{self, config::display};
use crate::support::translator::trans;

/// `RazorpayController::PAYMENT_CAPTURED`.
const PAYMENT_CAPTURED: &str = "captured";

/// `RazorpayController::PAID_STATUSES`: the payment states that count as money taken.
const PAID_STATUSES: [&str; 2] = ["captured", "authorized"];

/// `razorpay.payment.redirect`: the drop-in checkout for the cart, or the shopper sent back when
/// it cannot start.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let razorpay = RazorpayPayment;

    if !razorpay.has_valid_credentials().await? {
        return Ok(back(&session, something_went_wrong()));
    }

    match drop_in(&session, &razorpay).await {
        Ok(response) => Ok(response),
        Err(error) => {
            laravel::report(error);
            Ok(back(&session, something_went_wrong()))
        }
    }
}

/// The `try` of `redirect`.
async fn drop_in(session: &Session, razorpay: &RazorpayPayment) -> laravel::Result<Response> {
    let cart = cart().await.get_cart().await?;

    if cart.is_some() && requires_sign_in_to_checkout(session).await? {
        return redirect_to_sign_in();
    }

    let currency = currency_of(cart.as_ref());

    if !razorpay.is_currency_supported(&currency) {
        let message = trans(
            "razorpay::app.response.supported-currency-error",
            &[
                ("currency", &currency),
                ("supportedCurrencies", &razorpay.supported_currencies().join(", ")),
            ],
        );
        return Ok(back(session, message));
    }

    // `createOrder(null)` is a `TypeError` in PHP, which the `catch` turns into the generic error.
    let Some(cart) = cart else {
        return Err(laravel::Error::msg(
            "RazorpayPayment::createOrder(): Argument #1 ($cart) must be of type Cart, null given",
        ));
    };

    let razorpay_order = razorpay.create_order(&cart).await?;

    let payment = razorpay.prepare_payment_data(&cart, &razorpay_order).await?;

    let buy_now = if cart.is_buy_now == Some(true) {
        Some(buy_now_token(cart.id)?)
    } else {
        None
    };

    Ok(view("razorpay.drop-in-ui", json!({ "payment": payment, "buyNow": buy_now })).into_response())
}

/// `razorpay.payment.success`.
pub async fn payment_success(session: Session) -> laravel::Result<Response> {
    let razorpay = RazorpayPayment;

    if !razorpay.has_valid_credentials().await? {
        return to_cart(&session, something_went_wrong());
    }

    let request = input();

    let Some(razorpay_order_id) = text(&request, "razorpay_order_id") else {
        return to_cart(&session, something_went_wrong());
    };

    if request.get("error").is_some() {
        return handle_payment_error(&session, &request);
    }

    let razorpay_payment_id = text(&request, "razorpay_payment_id");
    let razorpay_signature = text(&request, "razorpay_signature");

    let is_valid_signature = razorpay
        .verify_signature(
            Some(razorpay_order_id.as_str()),
            razorpay_payment_id.as_deref(),
            razorpay_signature.as_deref(),
        )
        .await?;

    if !is_valid_signature {
        return to_cart(&session, something_went_wrong());
    }

    let facade = cart().await;

    let Some(model) = facade.get_cart().await? else {
        return to_cart(&session, something_went_wrong());
    };

    if facade.has_error().await? {
        return to_cart(&session, something_went_wrong());
    }

    if !payment_covers_cart(&razorpay, &request, &model).await? {
        return to_cart(&session, something_went_wrong());
    }

    let placed = async {
        let order = handle_payment_success(&request, &model).await?;
        facade.deactivate_cart().await?;
        laravel::Result::<Order>::Ok(order)
    };

    match placed.await {
        Ok(order) => {
            session.flash("order_id", order.id);
            Ok(routes_redirect("shop.checkout.onepage.success")?)
        }
        Err(error) => {
            laravel::report(error);
            to_cart(&session, something_went_wrong())
        }
    }
}

/// `razorpay.payment.cancel`.
pub async fn payment_fail(session: Session) -> laravel::Result<Response> {
    to_cart(&session, trans("razorpay::app.response.payment.cancelled", &[]))
}

/// `paymentCoversCart($request, $cart)`: Razorpay holds a payment of the Razorpay order, taken
/// in the cart's currency for its amount, that no order has used yet.
async fn payment_covers_cart(razorpay: &RazorpayPayment, request: &Value, cart: &CartModel) -> laravel::Result<bool> {
    let Some(payment_id) = text(request, "razorpay_payment_id") else {
        return Ok(false);
    };

    if OrderTransaction::query()
        .filter(OrderTransaction::transaction_id.eq(payment_id.as_str()))
        .exists()
        .await?
    {
        return Ok(false);
    }

    let Some(payment) = razorpay.fetch_payment(&payment_id).await? else {
        return Ok(false);
    };

    if payment["order_id"] != request["razorpay_order_id"]
        || !payment["status"]
            .as_str()
            .is_some_and(|status| PAID_STATUSES.contains(&status))
    {
        return Ok(false);
    }

    if display(&payment["currency"]).to_uppercase() != currency_of(Some(cart)) {
        return Ok(false);
    }

    Ok(payment["amount"].as_i64() == Some(razorpay.amount_in_subunits(cart)))
}

/// `handlePaymentError($request)`: the error Razorpay described, flashed on the way to the cart.
fn handle_payment_error(session: &Session, request: &Value) -> laravel::Result<Response> {
    let description = match &request["error"]["description"] {
        Value::Null => something_went_wrong(),
        description => display(description),
    };

    to_cart(session, description)
}

/// The `try` of `handlePaymentSuccess($request, $cart)`: the order, its invoice and the
/// transaction that paid for it.
async fn handle_payment_success(request: &Value, cart: &CartModel) -> laravel::Result<Order> {
    let mut order_data = order_resource(cart).await?;

    order_data["payment"]["additional"] = json!({
        "status": Invoice::STATUS_PAID,
        "razorpay_order_id": request["razorpay_order_id"],
        "razorpay_payment_id": request["razorpay_payment_id"],
    });

    let mut order = order_creation::create(&order_data).await?;

    laravel::model::update!(order {
        status: Some(Order::STATUS_PROCESSING.to_owned())
    })
    .await?;

    let invoice = invoices::create(prepare_invoice_data(&order).await?, None, None).await?;

    let method = payment_method(&order).await?;

    let amount = match &order_data["base_grand_total"] {
        Value::Null => Some(crate::checkout::decimal(0.0)),
        total => display(total).trim().parse().ok(),
    };

    create!(OrderTransaction {
        transaction_id: text(request, "razorpay_payment_id").unwrap_or_default(),
        status: Some(PAYMENT_CAPTURED.to_owned()),
        r#type: method.clone(),
        payment_method: method,
        order_id: order.id,
        invoice_id: invoice.id,
        amount: amount,
        data: Some(json!({
            "razorpay_order_id": request["razorpay_order_id"],
            "razorpay_payment_id": request["razorpay_payment_id"],
            "razorpay_signature": request["razorpay_signature"],
        })),
    })
    .await?;

    Ok(order)
}

/// `prepareInvoiceData($orderId)`: the items left to invoice. PHP hands an empty array to the
/// invoice repository when there are none, which fails the order's `try`.
async fn prepare_invoice_data(order: &Order) -> laravel::Result<NewInvoice> {
    let items: Vec<OrderItem> = order.items().get().await?;

    let items: Vec<_> = items
        .iter()
        .filter(|item| item.qty_to_invoice() > 0)
        .map(|item| (item.id, item.qty_to_invoice()))
        .collect();

    if items.is_empty() {
        return Err(laravel::Error::msg("Undefined array key \"order_id\""));
    }

    Ok(NewInvoice {
        order_id: order.id,
        invoice: NewInvoiceItems { items },
    })
}

/// `strtoupper($cart->base_currency_code ?? core()->getBaseCurrencyCode())`.
fn currency_of(cart: Option<&CartModel>) -> String {
    cart.and_then(|cart| cart.base_currency_code.clone())
        .unwrap_or_else(|| core::current().base_currency_code())
        .to_uppercase()
}

/// A request value PHP reads as truthy, as text.
fn text(request: &Value, key: &str) -> Option<String> {
    match request.get(key) {
        None | Some(Value::Null) => None,
        Some(value) => Some(display(value)).filter(|text| !text.is_empty() && text != "0"),
    }
}

fn something_went_wrong() -> String {
    trans("razorpay::app.response.something-went-wrong", &[])
}

/// `session()->flash('error', $message); return redirect()->back()`.
fn back(session: &Session, message: String) -> Response {
    session.flash("error", message);
    Redirect::back().into_response()
}

fn routes_redirect(route: &str) -> laravel::Result<Response> {
    Ok(crate::support::routes::redirect(route)?.into_response())
}

fn to_cart(session: &Session, message: String) -> laravel::Result<Response> {
    flash_and_redirect(session, "error", message, "shop.checkout.cart.index")
}
