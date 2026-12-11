//! Port of `packages/Webkul/Shop/src/Mail/Order`: the emails a customer receives about an order.

use laravel::mail::{Attachment, Mailable, Message};
use laravel::view::{data, view};
use serde::Serialize;
use serde_json::Value;

use super::sender;
use crate::models::sales::{Invoice, Order, OrderComment, Refund, Shipment};
use crate::sales::invoices;
use crate::support::core::pdf_handler;
use crate::support::translator::trans;
use crate::support::views::view_name;

/// Port of `Webkul\Shop\Mail\Order\InvoicedNotification`: the invoice of an order, sent to its
/// customer, or to the address a duplicate was asked for.
pub struct InvoicedNotification {
    pub invoice: Invoice,
    pub duplicate_invoice_email: Option<String>,
    /// The invoice as the mail's view and its PDF's view read it ([`invoice_data`]), which
    /// `build` can't load.
    ///
    /// [`invoice_data`]: crate::support::views::order_data::invoice_data
    pub data: Value,
}

impl Mailable for InvoicedNotification {
    /// `envelope()`, `content()` and `attachments()`: to the duplicate address, else the order's
    /// customer, with the caller loading the invoice's `order`.
    fn build(&self) -> laravel::Result<Message> {
        let order = loaded(self.invoice.order.try_loaded().and_then(Option::as_ref), "invoice")?;

        let email = match &self.duplicate_invoice_email {
            Some(email) => email.clone(),
            None => order.customer_email.clone().unwrap_or_default(),
        };

        let message = sender(Message::new())
            .to((email, order.customer_full_name()))
            .subject(trans("shop::app.emails.orders.invoiced.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.invoiced"),
                data! {
                    invoice => self.data,
                    duplicateInvoiceEmail => self.duplicate_invoice_email,
                },
            ));

        Ok(match self.attachment() {
            Ok(attachment) => message.attach(attachment),
            Err(error) => {
                laravel::report(error);

                message
            }
        })
    }
}

impl InvoicedNotification {
    /// `attachments()`: the invoice's PDF, `invoice-{id}.pdf`. PHP reports a failure to render it
    /// and sends the mail without it.
    fn attachment(&self) -> laravel::Result<Attachment> {
        let pdf = pdf_handler::generate_pdf(&invoices::pdf_markup(&self.data)?)?;

        Ok(Attachment::from_bytes(pdf, format!("invoice-{}.pdf", self.invoice.id)).content_type("application/pdf"))
    }
}

/// Port of `Webkul\Shop\Mail\Order\RefundedNotification`: a refund of an order, sent to its
/// customer.
pub struct RefundedNotification {
    pub refund: Refund,
    /// The refund as the view reads it (`order_data::refund_mail_data`).
    pub data: Value,
}

impl Mailable for RefundedNotification {
    /// `envelope()` and `content()`: to the order's customer, with the caller loading the
    /// refund's `order`.
    fn build(&self) -> laravel::Result<Message> {
        let order = loaded(self.refund.order.try_loaded().and_then(Option::as_ref), "refund")?;

        Ok(sender(Message::new())
            .to(customer_of(order))
            .subject(trans("shop::app.emails.orders.refunded.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.refunded"),
                data! { refund => self.data },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Order\ShippedNotification`: a shipment of an order, sent to its
/// customer.
pub struct ShippedNotification {
    pub shipment: Shipment,
    /// The shipment as the view reads it (`order_data::shipment_mail_data`).
    pub data: Value,
}

impl Mailable for ShippedNotification {
    /// `envelope()` and `content()`: to the order's customer, with the caller loading the
    /// shipment's `order`.
    fn build(&self) -> laravel::Result<Message> {
        let order = loaded(self.shipment.order.try_loaded(), "shipment")?;

        Ok(sender(Message::new())
            .to(customer_of(order))
            .subject(trans("shop::app.emails.orders.shipped.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.shipped"),
                data! { shipment => self.data },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Order\CommentedNotification`: a comment an admin left on an order,
/// sent to its customer.
pub struct CommentedNotification {
    pub comment: OrderComment,
}

impl Mailable for CommentedNotification {
    /// `envelope()` and `content()`: to the order's customer, with the caller loading the
    /// comment's `order`.
    fn build(&self) -> laravel::Result<Message> {
        let order = loaded(self.comment.order.try_loaded().and_then(Option::as_ref), "comment")?;

        Ok(sender(Message::new())
            .to(customer_of(order))
            .subject(trans("shop::app.emails.orders.commented.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.commented"),
                data! { comment => with_order(&self.comment, order)? },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Order\CreatedNotification`: the order a customer placed, sent to
/// them.
pub struct CreatedNotification {
    pub order: Order,
    /// The order as the view reads it (`order_data::order_mail_data`).
    pub data: Value,
}

impl Mailable for CreatedNotification {
    /// `envelope()` and `content()`: to the order's customer.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(customer_of(&self.order))
            .subject(trans("shop::app.emails.orders.created.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.created"),
                data! { order => self.data },
            )))
    }
}

/// Port of `Webkul\Shop\Mail\Order\CanceledNotification`: a canceled order, sent to its
/// customer.
pub struct CanceledNotification {
    pub order: Order,
    /// The order as the view reads it (`order_data::order_mail_data`).
    pub data: Value,
}

impl Mailable for CanceledNotification {
    /// `envelope()` and `content()`: to the order's customer.
    fn build(&self) -> laravel::Result<Message> {
        Ok(sender(Message::new())
            .to(customer_of(&self.order))
            .subject(trans("shop::app.emails.orders.canceled.subject", &[]))
            .view(view(
                view_name("shop::emails.orders.canceled"),
                data! { order => self.data },
            )))
    }
}

/// `$model->order`, which `build` cannot load itself.
fn loaded<'a>(order: Option<&'a Order>, model: &str) -> laravel::Result<&'a Order> {
    order.ok_or_else(|| laravel::Error::msg(format!("The {model}'s order is not loaded.")))
}

/// `new Address($order->customer_email, $order->customer_full_name)`.
fn customer_of(order: &Order) -> (String, String) {
    (
        order.customer_email.clone().unwrap_or_default(),
        order.customer_full_name(),
    )
}

/// The model as its view reads it: with its `order`, whose `customer_full_name` accessor the
/// views print.
fn with_order(model: &impl Serialize, order: &Order) -> laravel::Result<Value> {
    let mut data = serde_json::to_value(model)?;
    let mut order_data = serde_json::to_value(order)?;

    order_data["customer_full_name"] = order.customer_full_name().into();
    data["order"] = order_data;

    Ok(data)
}
