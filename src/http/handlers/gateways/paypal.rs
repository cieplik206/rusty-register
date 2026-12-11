//! `Webkul\Paypal\Http\Controllers\StandardController` (with the IPN listener it hands to
//! `Webkul\Paypal\Helpers\Ipn`) and `SmartButtonController`.

use laravel::cache;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::{collect_cart, invoice, order_of_cart, payment_method, redirect_to_sign_in, requires_sign_in_to_checkout};
use crate::checkout::{float, float_or_zero};
use crate::http::cart::cart;
use crate::http::handlers::shop::{input, json};
use crate::models::checkout::Cart as CartModel;
use crate::models::core::Currency;
use crate::models::sales::{Order, OrderTransaction};
use crate::payment::paypal::smart_button::{self, ApiException};
use crate::payment::paypal::standard::{self, INTENT_KEY};
use crate::payment::paypal::{format_currency_value, format_phone, paypal_url};
use crate::product::data::{is_empty, to_number};
use crate::sales::order_creation;
use crate::sales::transformers::order_resource_with_payment_data;
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::routes;
use crate::support::translator::trans;
use crate::support::views;

/// `new OrderResource($cart)`, whose payment keeps the request's `orderData` input.
async fn order_data(cart: &CartModel) -> laravel::Result<Value> {
    order_resource_with_payment_data(cart, input()["orderData"].clone()).await
}

// ---------------------------------------------------------------------------------------------
// StandardController
// ---------------------------------------------------------------------------------------------

/// `paypal.standard.redirect`: the page that posts the cart to PayPal, the session noting which
/// cart the payment was started for.
pub async fn redirect(session: Session) -> laravel::Result<Response> {
    let model = cart().await.get_cart().await?;

    if model.is_some() && requires_sign_in_to_checkout(&session).await? {
        return redirect_to_sign_in();
    }

    session.put(INTENT_KEY, model.as_ref().map(|cart| cart.id));

    if let Some(model) = &model {
        views::paypal::set_standard_form(
            paypal_url(standard::CODE, &Map::new()).await?,
            standard::form_fields(model).await?,
        );
    }

    Ok(view("paypal.standard-redirect", ()).into_response())
}

/// `paypal.standard.cancel`.
pub async fn cancel(session: Session) -> laravel::Result<Response> {
    session.flash("error", trans("shop::app.checkout.cart.paypal-payment-cancelled", &[]));

    Ok(routes::redirect("shop.checkout.cart.index")?.into_response())
}

/// `paypal.standard.success`: the order of the cart this session started the payment for, placed
/// once.
pub async fn success(session: Session) -> laravel::Result<Response> {
    let Some(cart_id) = session.get::<u32>(INTENT_KEY).filter(|id| *id != 0) else {
        return payment_not_started(&session);
    };

    if let Some(order) = order_of_cart(cart_id).await? {
        return order_placed(&session, &order);
    }

    let facade = cart().await;
    let model = facade.get_cart().await?;

    let Some(model) = model.filter(|cart| cart.id == cart_id) else {
        return payment_not_started(&session);
    };

    let order = order_creation::create(&order_data(&model).await?).await?;

    facade.deactivate_cart().await?;

    order_placed(&session, &order)
}

/// `paypal.standard.ipn`: PayPal's Instant Payment Notification, answering with an error only
/// when PayPal should send it again.
pub async fn ipn() -> laravel::Result<Response> {
    let post = match input() {
        Value::Object(post) => post,
        _ => Map::new(),
    };

    match process_ipn(&post).await {
        Ok(status) => Ok(json(StatusCode::OK, json!({ "status": status.value() }))),
        Err(error) => {
            laravel::report(error);
            Ok(json(
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({ "status": IpnStatus::Error.value() }),
            ))
        }
    }
}

/// `orderPlaced($order)`.
fn order_placed(session: &Session, order: &Order) -> laravel::Result<Response> {
    session.flash("order_id", order.id);

    Ok(routes::redirect("shop.checkout.onepage.success")?.into_response())
}

/// `paymentNotStarted()`: a return this session never started a payment for places nothing.
fn payment_not_started(session: &Session) -> laravel::Result<Response> {
    session.forget(INTENT_KEY);
    session.flash("error", trans("paypal::app.errors.payment-not-confirmed", &[]));

    Ok(routes::redirect("shop.checkout.cart.index")?.into_response())
}

/// Port of `Webkul\Paypal\Enums\IpnStatus`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IpnStatus {
    NotVerified,
    Ignored,
    WrongReceiver,
    CartNotIdentified,
    OrderNotPlaced,
    AmountMismatch,
    OrderSettled,
    AlreadySettled,
    Error,
}

impl IpnStatus {
    fn value(self) -> &'static str {
        match self {
            Self::NotVerified => "not_verified",
            Self::Ignored => "ignored",
            Self::WrongReceiver => "wrong_receiver",
            Self::CartNotIdentified => "cart_not_identified",
            Self::OrderNotPlaced => "order_not_placed",
            Self::AmountMismatch => "amount_mismatch",
            Self::OrderSettled => "order_settled",
            Self::AlreadySettled => "already_settled",
            Self::Error => "error",
        }
    }
}

/// `Ipn::processIpn($post)`.
async fn process_ipn(post: &Map<String, Value>) -> laravel::Result<IpnStatus> {
    if !post_back(post).await? {
        return Ok(IpnStatus::NotVerified);
    }

    let txn_type = post.get("txn_type").cloned().unwrap_or(Value::Null);
    if is_empty(&txn_type) || txn_type.as_str() == Some("recurring_payment") {
        return Ok(IpnStatus::Ignored);
    }

    // `PaypalPaymentStatus::tryFrom(..) !== PaypalPaymentStatus::COMPLETED`.
    if post.get("payment_status").and_then(Value::as_str) != Some("Completed") {
        return Ok(IpnStatus::Ignored);
    }

    if !paid_to_this_store(post).await? {
        return Ok(IpnStatus::WrongReceiver);
    }

    settle_payment(post).await
}

/// `Ipn::postBack()`: PayPal confirms it sent the notification.
async fn post_back(post: &Map<String, Value>) -> laravel::Result<bool> {
    let mut fields = Map::new();
    fields.insert("cmd".into(), json!("_notify-validate"));
    for (key, value) in post {
        fields.entry(key.clone()).or_insert_with(|| value.clone());
    }

    let response = laravel::http::client::post(standard::ipn_url().await?)
        .body(php::http_build_query(&fields), "application/x-www-form-urlencoded")
        .await;

    Ok(match response {
        Ok(response) => response.successful() && response.text() == "VERIFIED",
        Err(error) => {
            laravel::report(error);
            false
        }
    })
}

/// `Ipn::paidToThisStore()`: the payment went to the configured business account.
async fn paid_to_this_store(post: &Map<String, Value>) -> laravel::Result<bool> {
    let Some(account) = standard::business_account()
        .await?
        .filter(|account| !is_empty(&Value::String(account.clone())))
    else {
        return Ok(false);
    };

    Ok(["receiver_email", "business"]
        .into_iter()
        .filter_map(|key| post.get(key))
        .filter(|receiver| !is_empty(receiver))
        .any(|receiver| display(receiver).eq_ignore_ascii_case(&account)))
}

/// `Ipn::settlePayment()`: the cart's order, placed once under a lock, settled when the payment
/// covers it.
async fn settle_payment(post: &Map<String, Value>) -> laravel::Result<IpnStatus> {
    let cart_id = post
        .get("invoice")
        .and_then(to_number)
        .map_or(0, |id| id.trunc() as u32);

    if cart_id == 0 {
        return Ok(IpnStatus::CartNotIdentified);
    }

    cache::lock(&format!("paypal.standard.order.{cart_id}"), 30.seconds())?
        .block(10.seconds())
        .get(async || {
            let order = match order_of_cart(cart_id).await? {
                Some(order) => Some(order),
                None => ipn_place_order(post, cart_id).await?,
            };

            let Some(order) = order else {
                return Ok(IpnStatus::OrderNotPlaced);
            };

            if !payment_covers(
                post,
                float_or_zero(order.grand_total.as_ref()),
                order.order_currency_code.as_deref(),
            )
            .await?
            {
                return Ok(IpnStatus::AmountMismatch);
            }

            process_order(post, order).await
        })
        .await
}

/// `Ipn::placeOrder($cartId)`.
async fn ipn_place_order(post: &Map<String, Value>, cart_id: u32) -> laravel::Result<Option<Order>> {
    let Some((facade, model)) = collect_cart(cart_id).await? else {
        return Ok(None);
    };

    if !payment_covers(
        post,
        float_or_zero(model.grand_total.as_ref()),
        model.cart_currency_code.as_deref(),
    )
    .await?
    {
        return Ok(None);
    }

    let order = order_creation::create(&order_data(&model).await?).await?;

    facade.deactivate_cart().await?;

    Ok(Some(order))
}

/// `Ipn::paymentCovers($grandTotal, $currencyCode)`: PayPal took the amount in the currency.
async fn payment_covers(
    post: &Map<String, Value>,
    grand_total: f64,
    currency_code: Option<&str>,
) -> laravel::Result<bool> {
    let decimal = ipn_currency_decimal(currency_code).await? as i32;

    let gross = post.get("mc_gross").and_then(to_number).unwrap_or(0.0);
    let currency = post.get("mc_currency").map(display).unwrap_or_default();

    Ok(php::round(gross, decimal) == php::round(grand_total, decimal)
        && currency.to_uppercase() == currency_code.unwrap_or_default().to_uppercase())
}

/// `Ipn::currencyDecimal($currencyCode)`.
async fn ipn_currency_decimal(currency_code: Option<&str>) -> laravel::Result<u32> {
    let Some(code) = currency_code.filter(|code| !code.is_empty() && *code != "0") else {
        return Ok(2);
    };

    Ok(Currency::query()
        .filter(Currency::code.eq(code.to_uppercase()))
        .first()
        .await?
        .map_or(2, |currency| currency.decimal))
}

/// `Ipn::processOrder()`: the order set processing, and invoiced with the transaction when it
/// still can be.
async fn process_order(post: &Map<String, Value>, mut order: Order) -> laravel::Result<IpnStatus> {
    update!(order {
        status: Some(Order::STATUS_PROCESSING.to_owned())
    })
    .await?;

    if !order.can_invoice().await? {
        return Ok(IpnStatus::AlreadySettled);
    }

    let invoice = invoice(&order).await?;

    create!(OrderTransaction {
        transaction_id: post.get("txn_id").map(display).unwrap_or_default(),
        status: post.get("payment_status").map(display),
        r#type: Some(
            post.get("payment_type")
                .filter(|value| !value.is_null())
                .map_or_else(|| "instant".to_owned(), display)
        ),
        payment_method: payment_method(&order).await?,
        order_id: order.id,
        invoice_id: invoice.id,
        amount: order.grand_total.clone(),
        data: Some(Value::Object(post.clone())),
    })
    .await?;

    Ok(IpnStatus::OrderSettled)
}

// ---------------------------------------------------------------------------------------------
// SmartButtonController
// ---------------------------------------------------------------------------------------------

/// `SmartButtonController::APPROVED_STATUS`.
const APPROVED_STATUS: &str = "APPROVED";

/// A checkout requirement `validateOrder()` throws as a plain `\Exception`, shown to the shopper.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct CheckoutRefused(String);

/// `paypal.smart_button.create_order`: the PayPal order the shopper approves.
pub async fn create_order() -> laravel::Result<Response> {
    if !smart_button::is_available().await? {
        return Err(laravel::abort(404));
    }

    let created = async {
        let body = build_request_body().await?;
        smart_button::create_order(&body).await
    };

    match created.await {
        Ok(order) => Ok(json(StatusCode::OK, json!({ "result": order }))),
        Err(error) => Ok(error_response(error)),
    }
}

/// `paypal.smart_button.capture_order`: the approved PayPal order captured and turned into the
/// cart's order.
pub async fn capture_order(session: Session) -> laravel::Result<Response> {
    if !smart_button::is_available().await? {
        return Err(laravel::abort(404));
    }

    let facade = cart().await;

    if facade.has_error().await? || requires_sign_in_to_checkout(&session).await? {
        return redirect_to_cart();
    }

    let captured = async {
        facade.collect_totals().await?;

        if !approval_covers_cart(facade.get_cart().await?.as_ref()).await? {
            return redirect_to_cart();
        }

        smart_button::capture_order(&order_id().unwrap_or_default()).await?;

        save_order(&session).await
    };

    match captured.await {
        Ok(response) => Ok(response),
        Err(error) => Ok(error_response(error)),
    }
}

/// `request()->input('orderData.orderID')`, when given.
fn order_id() -> Option<String> {
    match &input()["orderData"]["orderID"] {
        value if is_empty(value) => None,
        value => Some(display(value)),
    }
}

/// `buildRequestBody()`: the PayPal order for the cart, paid by its billing address.
async fn build_request_body() -> laravel::Result<Value> {
    let model = cart()
        .await
        .get_cart()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"billing_address\" on null"))?;

    let billing_address = model
        .billing_address()
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property \"address\" on null"))?;

    let (line_1, line_2) = address_lines(&billing_address.address);

    let mut data = json!({
        "intent": "CAPTURE",
        "payer": {
            "name": {
                "given_name": billing_address.first_name,
                "surname": billing_address.last_name,
            },
            "address": {
                "address_line_1": line_1,
                "address_line_2": line_2,
                "admin_area_2": billing_address.city,
                "admin_area_1": billing_address.state,
                "postal_code": billing_address.postcode,
                "country_code": billing_address.country,
            },
            "email_address": billing_address.email,
        },
        "application_context": {
            "shipping_preference": "NO_SHIPPING",
        },
        "purchase_units": [{
            "amount": {
                "value": format_currency_value(payable_total(&model).await?),
                "currency_code": model.cart_currency_code,
                "breakdown": amount_breakdown(&model).await?,
            },
            "items": line_items(&model).await?,
        }],
    });

    if let Some(phone) = billing_address
        .phone
        .as_deref()
        .filter(|phone| !phone.is_empty() && *phone != "0")
    {
        data["payer"]["phone"] = json!({
            "phone_type": "MOBILE",
            "phone_number": { "national_number": format_phone(phone) },
        });
    }

    if model.have_stockable_items().await?
        && let Some(shipping_address) = model.shipping_address().first().await?
    {
        data["application_context"]["shipping_preference"] = json!("SET_PROVIDED_ADDRESS");
        data["purchase_units"][0]["shipping"] = json!({
            "address": {
                "address_line_1": line_1,
                "address_line_2": line_2,
                "admin_area_2": shipping_address.city,
                "admin_area_1": shipping_address.state,
                "postal_code": shipping_address.postcode,
                "country_code": shipping_address.country,
            },
        });
    }

    Ok(data)
}

/// `buildAmountBreakdown($cart)`.
async fn amount_breakdown(cart: &CartModel) -> laravel::Result<Value> {
    let mut breakdown = Map::new();

    for (component, value) in payable_components(cart).await? {
        breakdown.insert(
            component.to_owned(),
            json!({
                "currency_code": cart.cart_currency_code,
                "value": format_currency_value(value),
            }),
        );
    }

    Ok(Value::Object(breakdown))
}

/// `getLineItems($cart)`.
async fn line_items(cart: &CartModel) -> laravel::Result<Value> {
    let mut items = Vec::new();

    for item in cart.items().get().await? {
        let stockable = crate::product::types::is_stockable(item.r#type.as_deref().unwrap_or_default());

        items.push(json!({
            "unit_amount": {
                "currency_code": cart.cart_currency_code,
                "value": format_currency_value(float(&item.price)),
            },
            "quantity": item.quantity,
            "name": item.name,
            "sku": item.sku,
            "category": if stockable { "PHYSICAL_GOODS" } else { "DIGITAL_GOODS" },
        }));
    }

    Ok(Value::Array(items))
}

/// `getAddressLines($address)`: the first line, and the rest on one line.
fn address_lines(address: &str) -> (String, String) {
    match address.split_once('\n') {
        Some((first, rest)) => (first.to_owned(), rest.replace("\r\n", " ").replace(['\r', '\n'], " ")),
        None => (address.to_owned(), String::new()),
    }
}

/// `payableComponents($cart)`, in PHP's order.
async fn payable_components(cart: &CartModel) -> laravel::Result<[(&'static str, f64); 4]> {
    let shipping = cart
        .selected_shipping_rate()
        .await?
        .and_then(|rate| rate.price)
        .unwrap_or(0.0);

    Ok([
        ("item_total", float_or_zero(cart.sub_total.as_ref())),
        ("shipping", shipping),
        ("tax_total", float_or_zero(cart.tax_total.as_ref())),
        ("discount", float_or_zero(cart.discount_amount.as_ref())),
    ])
}

/// `payableTotal($cart)`.
async fn payable_total(cart: &CartModel) -> laravel::Result<f64> {
    let [(_, item_total), (_, shipping), (_, tax_total), (_, discount)] = payable_components(cart).await?;

    Ok(item_total + shipping + tax_total - discount)
}

/// `saveOrder()`: the captured cart's order, placed once, invoiced with PayPal's transaction.
async fn save_order(session: &Session) -> laravel::Result<Response> {
    let facade = cart().await;

    if facade.has_error().await? {
        return redirect_to_cart();
    }

    let saved = async {
        facade.collect_totals().await?;

        validate_order().await?;

        let model = facade
            .get_cart()
            .await?
            .ok_or_else(|| laravel::Error::msg("Attempt to read property \"id\" on null"))?;

        if let Some(placed) = order_of_cart(model.id).await? {
            session.flash("order_id", placed.id);

            return Ok(json(StatusCode::OK, json!({ "success": true })));
        }

        if !capture_covers_cart(&model).await? {
            return redirect_to_cart();
        }

        let mut order = order_creation::create(&order_data(&model).await?).await?;

        update!(order {
            status: Some("processing".to_owned())
        })
        .await?;

        if order.can_invoice().await? {
            let invoice = invoice(&order).await?;

            if let Some(order_id) = order_id() {
                let details = smart_button::get_order(&order_id).await?;

                create!(OrderTransaction {
                    transaction_id: display(&details["id"]),
                    status: Some(display(&details["status"])),
                    r#type: Some(display(&details["intent"])),
                    amount: display(&details["purchase_units"][0]["amount"]["value"])
                        .parse::<laravel::numeric::Decimal>()
                        .ok(),
                    payment_method: payment_method(&order).await?,
                    order_id: order.id,
                    invoice_id: invoice.id,
                    data: Some(json!({
                        "purchase_units": details["purchase_units"],
                        "payer": details["payer"],
                    })),
                })
                .await?;
            }
        }

        facade.deactivate_cart().await?;

        session.flash("order_id", order.id);

        Ok(json(StatusCode::OK, json!({ "success": true })))
    };

    saved.await.inspect_err(|_| {
        session.flash("error", trans("shop::app.common.error", &[]));
    })
}

/// `approvalCoversCart($cart)`: the shopper approved one purchase unit of the cart's total.
async fn approval_covers_cart(cart: Option<&CartModel>) -> laravel::Result<bool> {
    let (Some(cart), Some(order_id)) = (cart, order_id()) else {
        return Ok(false);
    };

    let order = smart_button::get_order(&order_id).await?;

    let units = order["purchase_units"].as_array().map_or(0, Vec::len);

    if order["status"].as_str() != Some(APPROVED_STATUS) || units != 1 {
        return Ok(false);
    }

    amount_matches_cart(&order["purchase_units"][0]["amount"], cart).await
}

/// `captureCoversCart($cart)`: PayPal captured the cart's total.
async fn capture_covers_cart(cart: &CartModel) -> laravel::Result<bool> {
    let Some(order_id) = order_id() else {
        return Ok(false);
    };

    let details = smart_button::get_order(&order_id).await?;

    amount_matches_cart(&details["purchase_units"][0]["payments"]["captures"][0]["amount"], cart).await
}

/// `amountMatchesCart($amount, $cart)`.
async fn amount_matches_cart(amount: &Value, cart: &CartModel) -> laravel::Result<bool> {
    if amount["value"].is_null() || amount["currency_code"].is_null() {
        return Ok(false);
    }

    let value = to_number(&amount["value"]).unwrap_or(0.0);

    Ok(
        format_currency_value(value) == format_currency_value(payable_total(cart).await?)
            && display(&amount["currency_code"]).to_uppercase()
                == cart.cart_currency_code.clone().unwrap_or_default().to_uppercase(),
    )
}

/// `validateOrder()`: the cart can be checked out.
async fn validate_order() -> laravel::Result<()> {
    let core = core::load().await?;
    let facade = cart().await;
    let refuse = |message: String| Err(CheckoutRefused(message).into());

    let model = facade
        .get_cart()
        .await?
        .ok_or_else(|| laravel::Error::msg("Attempt to read property on null"))?;

    let minimum_order_amount = to_number(&core.config_data("sales.order_settings.minimum_order.minimum_order_amount"))
        .filter(|amount| *amount != 0.0)
        .unwrap_or(0.0);

    if !facade.have_minimum_order_amount().await? {
        return refuse(trans(
            "shop::app.checkout.cart.minimum-order-message",
            &[("amount", &core.currency(minimum_order_amount).await?)],
        ));
    }

    let have_stockable_items = model.have_stockable_items().await?;

    if have_stockable_items && model.shipping_address().first().await?.is_none() {
        return refuse(trans("shop::app.checkout.cart.check-shipping-address", &[]));
    }

    if model.billing_address().first().await?.is_none() {
        return refuse(trans("shop::app.checkout.cart.check-billing-address", &[]));
    }

    if have_stockable_items && model.selected_shipping_rate().await?.is_none() {
        return refuse(trans("shop::app.checkout.cart.specify-shipping-method", &[]));
    }

    if model.payment().first().await?.is_none() {
        return refuse(trans("shop::app.checkout.cart.specify-payment-method", &[]));
    }

    Ok(())
}

/// `errorResponse($e)`: a message the gateway sent as JSON passes through as it is; a failure of
/// the store's own code is reported and shown as a generic message; any other message is shown.
fn error_response(error: laravel::Error) -> Response {
    let message = error.to_string();

    if let Ok(decoded @ (Value::Object(_) | Value::Array(_))) = serde_json::from_str::<Value>(&message) {
        return json(StatusCode::BAD_REQUEST, decoded);
    }

    if error.downcast_ref::<ApiException>().is_some() || error.downcast_ref::<CheckoutRefused>().is_some() {
        return json(StatusCode::BAD_REQUEST, json!({ "message": message }));
    }

    // A `QueryException` or an `ErrorException` (`RuntimeError`, an unreadable answer, among them).
    laravel::report(error);

    json(
        StatusCode::BAD_REQUEST,
        json!({ "message": trans("paypal::app.errors.something-went-wrong", &[]) }),
    )
}

/// `redirectToCart()`.
fn redirect_to_cart() -> laravel::Result<Response> {
    Ok(json(
        StatusCode::FORBIDDEN,
        json!({ "redirect_url": routes::url("shop.checkout.cart.index", Vec::new())? }),
    ))
}
