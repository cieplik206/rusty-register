//! The listeners of `checkout.order.save.after` the storefront's checkout depends on, from the
//! packages that register them: `Webkul\CartRule\Listeners\Order::manageCartRule` and
//! `Webkul\Checkout\Listeners\OrderEventsHandler::onOrderPlaced`. Invoicing an order when it is
//! placed (`Webkul\Payment\Listeners\GenerateInvoice`) is the work of the payment package whose
//! method it is, on [`OrderSaved`].

use laravel::event::{Event, listener};

use crate::cart_rule::listeners::{OrderCartRules, manage_cart_rule};
use crate::checkout::float_or_zero;
use crate::events::OrderSaved;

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
