//! Acme Pay, a test add-on: a declarative section on the admin order screen.
//!
//! For orders paid by bank transfer (`moneytransfer`) it shows the transfer's reference, amount
//! and status at `admin.order.details.payment`, and an action that records the transfer as
//! received. The core renders the section from its own production bundle: installing this
//! package needs no frontend build.
//!
//! Install: add the dependency and register the provider next to the core's.
//!
//! ```no_run
//! # let application = laravel::Application::configure().with_providers(|providers| {
//! providers.add(rusty_register::RustyRegisterServiceProvider);
//! providers.add(acme_pay::AcmePayServiceProvider);
//! # });
//! ```

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::create;
use laravel::prelude::*;
use rusty_register::admin_ui::sections::{Action, OrderContext, Panel, Section, SectionFuture, SectionProvider, Tone};
use rusty_register::admin_ui::{self, sections};
use rusty_register::models::sales::{Order, OrderComment, OrderPayment};

/// The payment method the section belongs to.
pub const PAYMENT_METHOD: &str = "moneytransfer";

/// The section's id at `admin.order.details.payment`.
pub const SECTION_ID: &str = "acme-pay.transfer";

/// The permission that shows the section.
pub const VIEW_PERMISSION: &str = "sales.orders.view";

/// The permission that confirms a transfer: the one that creates invoices, since confirming a
/// transfer is what lets the order be invoiced.
pub const CONFIRM_PERMISSION: &str = "sales.invoices.create";

/// The order comment that records a received transfer.
pub const RECEIVED_COMMENT: &str = "Acme Pay: bank transfer received.";

pub struct AcmePayServiceProvider;

impl ServiceProvider for AcmePayServiceProvider {
    fn register(&self, app: &mut Registrar) {
        sections::register(app, sections::ORDER_DETAILS_PAYMENT, TransferSection);
        admin_ui::admin_routes(app, |route| {
            route.post("/acme-pay/orders/{order}/confirm-transfer", confirm_transfer);
        });
    }
}

/// The URL of the confirm action for an order.
#[must_use]
pub fn confirm_url(order: u32) -> String {
    let prefix = laravel::config()
        .section::<rusty_register::config::bagisto::Bagisto>()
        .admin_url
        .clone();
    let prefix = prefix.trim_matches('/');
    let path = if prefix.is_empty() {
        format!("/acme-pay/orders/{order}/confirm-transfer")
    } else {
        format!("/{prefix}/acme-pay/orders/{order}/confirm-transfer")
    };
    laravel::url::to(&path)
}

async fn received(order: u32) -> laravel::Result<bool> {
    Ok(OrderComment::query()
        .filter(OrderComment::order_id.eq(Some(order)))
        .filter(OrderComment::comment.eq(RECEIVED_COMMENT.to_owned()))
        .first()
        .await?
        .is_some())
}

struct TransferSection;

impl SectionProvider<OrderContext> for TransferSection {
    fn id(&self) -> &str {
        SECTION_ID
    }

    fn order(&self) -> i32 {
        10
    }

    fn permission(&self) -> Option<&str> {
        Some(VIEW_PERMISSION)
    }

    fn resolve<'a>(&'a self, context: &'a OrderContext) -> SectionFuture<'a> {
        Box::pin(async move {
            let order = &context.order;
            if order.payment_method.as_deref() != Some(PAYMENT_METHOD) {
                return Ok(None);
            }
            let received = received(order.id).await?;
            let currency = order.order_currency_code.clone().unwrap_or_else(|| "USD".to_owned());

            let mut panel = Panel::new("Acme Pay — bank transfer")
                .description("Payments reconciled by Acme Pay.")
                .status(
                    if received {
                        "Transfer received"
                    } else {
                        "Awaiting transfer"
                    },
                    if received { Tone::Success } else { Tone::Warning },
                )
                .text("Reference", format!("AP-{}", order.increment_id))
                .money("Amount due", order.grand_total, currency)
                // Shown as text: a value is never markup, whatever it holds.
                .text("Bank memo", format!("<b>ACME {}</b>", order.increment_id))
                .badge("Channel", "Bank transfer", Tone::Info)
                .link("Acme Pay documentation", "https://example.com/acme-pay/docs");

            if !received && context.admin.can(CONFIRM_PERMISSION) {
                panel = panel.action(
                    Action::post("confirm-transfer", "Confirm transfer received", confirm_url(order.id))
                        .confirm("Record the bank transfer for this order as received?")
                        .tone(Tone::Success),
                );
            }

            Ok(Some(Section::panel(panel)))
        })
    }
}

/// `POST {admin}/acme-pay/orders/{order}/confirm-transfer`: records the order's transfer as
/// received. It checks for itself what the screen only reflected: the admin's permission, that
/// the order exists and that it is paid by bank transfer.
async fn confirm_transfer(session: Session, Params(order): Params<u32>) -> laravel::Result<Response> {
    admin_ui::authorize(CONFIRM_PERMISSION)?;

    let order = Order::find_or_fail(order).await?;
    let method = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?
        .map(|payment| payment.method);
    if method.as_deref() != Some(PAYMENT_METHOD) {
        return Err(laravel::abort(403));
    }

    if !received(order.id).await? {
        create!(OrderComment {
            order_id: order.id,
            comment: RECEIVED_COMMENT.to_owned(),
            customer_notified: false,
        })
        .await?;
    }

    session.flash("success", "Acme Pay: the transfer is recorded as received.");
    Ok(Redirect::to(rusty_register::support::routes::url(
        "admin.sales.orders.view",
        vec![order.id.into()],
    )?)
    .into_response())
}
