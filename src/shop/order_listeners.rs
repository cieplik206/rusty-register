//! The listeners of `checkout.order.save.after` the storefront's checkout depends on, from the
//! packages that register them: `Webkul\CartRule\Listeners\Order::manageCartRule`,
//! `Webkul\Checkout\Listeners\OrderEventsHandler::onOrderPlaced` and
//! `Webkul\Payment\Listeners\GenerateInvoice::handle`.

use laravel::event::{Event, listener};

use crate::cart_rule::listeners::{OrderCartRules, manage_cart_rule};
use crate::checkout::float_or_zero;
use crate::events::OrderSaved;
use crate::models::sales::OrderItem;
use crate::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use crate::support::core::{self, config::display, config::is_truthy};

/// `CartRule\Listeners\Order::manageCartRule`: counts the order's use of its cart rules and coupon,
/// inside the order's transaction so a used-up coupon rolls the order back.
#[listener(at_dispatch)]
pub async fn manage_cart_rule_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
    let order = &event.order;

    manage_cart_rule(&OrderCartRules {
        discount_amount: float_or_zero(order.discount_amount.as_ref()),
        applied_cart_rule_ids: order.applied_cart_rule_ids.clone().unwrap_or_default(),
        coupon_code: order.coupon_code.clone(),
        customer_id: order.customer_id,
    })
    .await
}

/// `OrderEventsHandler::onOrderPlaced`: a buy now purchase's products taken back out of the
/// shopper's basket.
#[listener(at_dispatch)]
pub async fn remove_buy_now_items_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
    let Some(cart_id) = event.order.cart_id else {
        return Ok(());
    };

    crate::http::cart::cart()
        .await
        .remove_buy_now_items_from_basket(cart_id as u32)
        .await
}

/// `GenerateInvoice::handle`: an order paid on delivery or by transfer is invoiced at once when
/// its method is set to.
#[listener]
pub async fn generate_invoice_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
    let order = &event.order;
    let core = core::load().await?;

    let Some(payment) = order.payment().first().await? else {
        return Ok(());
    };

    if !matches!(payment.method.as_str(), "cashondelivery" | "moneytransfer") {
        return Ok(());
    }

    let config = |field: &str| core.config_data(&format!("sales.payment_methods.{}.{field}", payment.method));

    if !is_truthy(&config("generate_invoice")) {
        return Ok(());
    }

    let items: Vec<OrderItem> = order.items().get().await?;

    let invoice_state = Some(display(&config("invoice_status"))).filter(|state| !state.is_empty());
    let order_state = Some(display(&config("order_status"))).filter(|state| !state.is_empty());

    invoices::create(
        NewInvoice {
            order_id: order.id,
            invoice: NewInvoiceItems {
                items: items.iter().map(|item| (item.id, item.qty_to_invoice())).collect(),
            },
        },
        invoice_state.as_deref(),
        order_state.as_deref(),
    )
    .await?;

    Ok(())
}
