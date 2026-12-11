//! Port of `packages/Webkul/Shop/src/Listeners/{Base,Order,Invoice,Shipment,Refund}.php`: the
//! customer is mailed their placed and canceled orders and each invoice, shipment, refund and
//! notified comment of them, in the locale they ordered in.

use laravel::event::{Event, listener};
use laravel::mail::{self, Mailable};
use laravel::model::update;
use serde_json::Value;

use super::mail::{
    CanceledNotification, CommentedNotification, CreatedNotification, InvoicedNotification, RefundedNotification,
    ShippedNotification,
};
use crate::events::{
    InvoiceDuplicateEmailRequested, InvoiceSaved, OrderCanceled, OrderCommentCreated, OrderSaved, RefundSaved,
    ShipmentSaved,
};
use crate::models::sales::{
    Invoice, InvoiceItem, Order, OrderComment, OrderItem, Refund, RefundItem, Shipment, ShipmentItem,
};
use crate::support::core;
use crate::support::core::config::is_truthy;
use crate::support::translator;
use crate::support::views::order_data;

/// `Base::getLocale($object)`: the locale its first item was ordered in, else `en`.
fn locale_of(additional: Option<&Value>) -> String {
    additional
        .and_then(|additional| additional.get("locale"))
        .and_then(Value::as_str)
        .unwrap_or("en")
        .to_owned()
}

/// `Base::prepareMail($entity, $notification)`: queues the mail in the customer's locale, then
/// switches back.
async fn prepare_mail(locale: String, notification: impl Mailable + 'static) {
    let previous_locale = core::current()
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_else(translator::locale);

    translator::set_locale(locale);

    if let Err(error) = mail::queue(notification).await {
        tracing::error!("Error in Sending Email{error}");
    }

    translator::set_locale(previous_locale);
}

/// `core()->getConfigData('emails.general.notifications.emails.general.notifications.{key}')`.
fn notifies(key: &str) -> bool {
    is_truthy(&core::current().config_data(&format!(
        "emails.general.notifications.emails.general.notifications.{key}"
    )))
}

/// `report($e)`.
fn report(result: laravel::Result<()>) -> laravel::Result<()> {
    if let Err(error) = result {
        tracing::error!("{error}");
    }

    Ok(())
}

/// `$model->order`, loaded by the caller.
fn order_of<'a>(order: Option<&'a Order>, model: &str) -> laravel::Result<&'a Order> {
    order.ok_or_else(|| laravel::Error::msg(format!("The {model}'s order is not loaded.")))
}

/// `Base::getLocale($order)`: the locale of the order's first top-level item.
async fn order_locale(order: &Order) -> laravel::Result<String> {
    let first_item = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .first()
        .await?;

    Ok(locale_of(first_item.as_ref().and_then(|item| item.additional.as_ref())))
}

/// `Order::afterCreated($order)`: mails the customer the order they placed.
async fn order_after_created(order: &Order) -> laravel::Result<()> {
    if !notifies("new_order") {
        return Ok(());
    }

    let data = order_data::order_mail_data(order).await?;

    prepare_mail(
        order_locale(order).await?,
        CreatedNotification {
            order: order.clone(),
            data,
        },
    )
    .await;

    Ok(())
}

/// `checkout.order.save.after` → `Order::afterCreated`.
#[listener]
pub async fn mail_created_order(event: Event<OrderSaved>) -> laravel::Result<()> {
    report(order_after_created(&event.order).await)
}

/// `Order::afterCanceled($order)`: mails the customer that their order was canceled.
async fn order_after_canceled(order: &Order) -> laravel::Result<()> {
    if !notifies("cancel_order") {
        return Ok(());
    }

    let data = order_data::order_mail_data(order).await?;

    prepare_mail(
        order_locale(order).await?,
        CanceledNotification {
            order: order.clone(),
            data,
        },
    )
    .await;

    Ok(())
}

/// `sales.order.cancel.after` → `Order::afterCanceled`.
#[listener]
pub async fn mail_canceled_order(event: Event<OrderCanceled>) -> laravel::Result<()> {
    report(order_after_canceled(&event.order).await)
}

/// `Invoice::afterCreated($invoice, $duplicateInvoiceEmail)`: mails the invoice, then marks that
/// invoice alone as emailed.
async fn invoice_after_created(invoice: &Invoice, duplicate_invoice_email: Option<String>) -> laravel::Result<()> {
    if !notifies("new_invoice") {
        return Ok(());
    }

    let mut invoice = Invoice::find_or_fail(invoice.id).await?;
    invoice.load(Invoice::order).await?;

    let first_item = InvoiceItem::query()
        .filter(InvoiceItem::invoice_id.eq(Some(invoice.id)))
        .filter(InvoiceItem::parent_id.is_null())
        .first()
        .await?;

    let data = order_data::invoice_data(&invoice).await?;

    prepare_mail(
        locale_of(first_item.as_ref().and_then(|item| item.additional.as_ref())),
        InvoicedNotification {
            invoice: invoice.clone(),
            duplicate_invoice_email,
            data,
        },
    )
    .await;

    update!(Invoice::query().filter(Invoice::id.eq(invoice.id)) { email_sent: true }).await?;

    Ok(())
}

/// `sales.invoice.save.after` → `Invoice::afterCreated`.
#[listener]
pub async fn mail_invoice(event: Event<InvoiceSaved>) -> laravel::Result<()> {
    report(invoice_after_created(&event.invoice, None).await)
}

/// `sales.invoice.send_duplicate_email` → `Invoice::afterCreated`.
#[listener]
pub async fn mail_duplicate_invoice(event: Event<InvoiceDuplicateEmailRequested>) -> laravel::Result<()> {
    report(invoice_after_created(&event.invoice, Some(event.duplicate_invoice_email.clone())).await)
}

/// `Shipment::afterCreated($shipment)`: mails the shipment, then marks that shipment alone as
/// emailed.
async fn shipment_after_created(shipment: &Shipment) -> laravel::Result<()> {
    if !notifies("new_shipment") {
        return Ok(());
    }

    let mut shipment = Shipment::find_or_fail(shipment.id).await?;
    shipment.load(Shipment::order).await?;

    let first_item = ShipmentItem::query()
        .filter(ShipmentItem::shipment_id.eq(shipment.id))
        .first()
        .await?;

    let order = order_of(shipment.order.try_loaded(), "shipment")?;
    let data = order_data::shipment_mail_data(&shipment, order).await?;

    prepare_mail(
        locale_of(first_item.as_ref().and_then(|item| item.additional.as_ref())),
        ShippedNotification {
            shipment: shipment.clone(),
            data,
        },
    )
    .await;

    update!(Shipment::query().filter(Shipment::id.eq(shipment.id)) { email_sent: true }).await?;

    Ok(())
}

/// `sales.shipment.save.after` → `Shipment::afterCreated`.
#[listener]
pub async fn mail_shipment(event: Event<ShipmentSaved>) -> laravel::Result<()> {
    report(shipment_after_created(&event.shipment).await)
}

/// `Refund::afterCreated($refund)`: mails the refund, then marks that refund alone as emailed.
async fn refund_after_created(refund: &Refund) -> laravel::Result<()> {
    if !notifies("new_refund") {
        return Ok(());
    }

    let mut refund = Refund::find_or_fail(refund.id).await?;
    refund.load(Refund::order).await?;

    let first_item = RefundItem::query()
        .filter(RefundItem::refund_id.eq(Some(refund.id)))
        .filter(RefundItem::parent_id.is_null())
        .first()
        .await?;

    let order = order_of(refund.order.try_loaded().and_then(Option::as_ref), "refund")?;
    let data = order_data::refund_mail_data(&refund, order).await?;

    prepare_mail(
        locale_of(first_item.as_ref().and_then(|item| item.additional.as_ref())),
        RefundedNotification {
            refund: refund.clone(),
            data,
        },
    )
    .await;

    update!(Refund::query().filter(Refund::id.eq(refund.id)) { email_sent: true }).await?;

    Ok(())
}

/// `sales.refund.save.after` → `Refund::afterCreated`.
#[listener]
pub async fn mail_refund(event: Event<RefundSaved>) -> laravel::Result<()> {
    report(refund_after_created(&event.refund).await)
}

/// `Order::afterCommented($comment)`: mails the customer a comment they are to be notified of.
async fn order_after_commented(comment: &OrderComment) -> laravel::Result<()> {
    if !comment.customer_notified {
        return Ok(());
    }

    let mut comment = OrderComment::find_or_fail(comment.id).await?;
    comment.load(OrderComment::order).await?;

    let first_item = match comment.order_id {
        Some(order_id) => {
            OrderItem::query()
                .filter(OrderItem::order_id.eq(order_id))
                .filter(OrderItem::parent_id.is_null())
                .first()
                .await?
        }
        None => None,
    };

    prepare_mail(
        locale_of(first_item.as_ref().and_then(|item| item.additional.as_ref())),
        CommentedNotification { comment },
    )
    .await;

    Ok(())
}

/// `sales.order.comment.create.after` → `Order::afterCommented`.
#[listener]
pub async fn mail_order_comment(event: Event<OrderCommentCreated>) -> laravel::Result<()> {
    report(order_after_commented(&event.comment).await)
}
