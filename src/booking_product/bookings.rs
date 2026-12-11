//! Port of `Webkul\BookingProduct\Repositories\BookingRepository::create` and the
//! `Webkul\BookingProduct\Listeners\Order` listener: the bookings an order makes of its booking
//! items.

use laravel::event::{Event, listener};
use laravel::model::create;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use super::slots::day_bounds;
use super::{booking_product_of, int, timestamp};
use crate::events::{BookingSaved, BookingSaving, OrderSaved};
use crate::models::booking_product::Booking;
use crate::models::sales::{Order, OrderItem};
use crate::support::core::config::display;

/// `Listeners\Order::afterPlaceOrder` (`checkout.order.save.after`), run with the order's other
/// listeners inside its transaction.
#[listener(at_dispatch)]
pub async fn create_bookings_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
    create_bookings(&event.order).await
}

/// Port of `BookingRepository::create`: a booking for each booking item of the order, over its
/// slot, rental days or event.
pub async fn create_bookings(order: &Order) -> laravel::Result<()> {
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(Some(order.id)))
        .order_by(OrderItem::id)
        .get()
        .await?;

    for item in items {
        if item.r#type.as_deref() != Some("booking") {
            continue;
        }

        BookingSaving {
            order_item: item.clone(),
        }
        .dispatch()
        .await?;

        let additional = item.additional.clone().unwrap_or(Value::Null);
        let booking_item = &additional["booking"];

        let (from, to) = booking_period(booking_item)?;

        let allow_cancellation = match item.product_id {
            Some(product_id) => booking_product_of(product_id)
                .await?
                .is_none_or(|booking_product| booking_product.allow_cancellation),
            None => true,
        };

        let ticket_id = match &booking_item["ticket_id"] {
            Value::Null => None,
            ticket_id => u64::try_from(int(ticket_id)).ok(),
        };

        let booking = create!(Booking {
            qty: item.qty_ordered,
            from: from,
            to: to,
            allow_cancellation: allow_cancellation,
            order_id: Some(order.id),
            order_item_id: Some(item.id),
            product_id: item.product_id,
            booking_product_event_ticket_id: ticket_id,
        })
        .await?;

        BookingSaved { booking }.dispatch().await?;
    }

    Ok(())
}

/// The booking's `from` and `to` timestamps: its slot's, or its rental days' from the start of
/// the first to the last second of the last.
fn booking_period(booking_item: &Value) -> laravel::Result<(Option<i32>, Option<i32>)> {
    let to_i32 = |value: i64| i32::try_from(value).ok();
    let slot = &booking_item["slot"];

    if !slot.is_null() {
        if !slot["from"].is_null() && !slot["to"].is_null() {
            return Ok((to_i32(int(&slot["from"])), to_i32(int(&slot["to"]))));
        }

        let slot = display(slot);
        let mut timestamps = slot.split('-');
        let from = int(&json!(timestamps.next().unwrap_or_default()));
        let to = int(&json!(timestamps.next().unwrap_or_default()));

        return Ok((to_i32(from), to_i32(to)));
    }

    if !booking_item["date_from"].is_null() && !booking_item["date_to"].is_null() {
        let from = day_bounds(&display(&booking_item["date_from"]), false)?;
        // `$date_to.' 23:59:59'`.
        let to = day_bounds(&display(&booking_item["date_to"]), false)?.checked_add(86_399.seconds())?;

        return Ok((to_i32(timestamp(&from)), to_i32(timestamp(&to))));
    }

    Ok((None, None))
}
