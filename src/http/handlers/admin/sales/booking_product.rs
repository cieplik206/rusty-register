//! Port of `Webkul\Admin\Http\Controllers\Sales\BookingProductController`: the booking settings
//! and slots the admin order form offers for a booking product.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::booking_product::{event_ticket, local, slots};
use crate::models::booking_product::{BookingProduct, BookingProductRentalSlot, BookingProductTableSlot};
use crate::models::product::Product;
use crate::product::type_instance::type_instance;
use crate::support::core;
use crate::support::core::config::display;

/// The booking types the controller has a helper for.
const HELPED_TYPES: [&str; 5] = ["default", "appointment", "rental", "event", "table"];

async fn booking_product(product_id: u64) -> laravel::Result<Option<BookingProduct>> {
    let Ok(product_id) = u32::try_from(product_id) else {
        return Ok(None);
    };

    BookingProduct::query()
        .filter(BookingProduct::product_id.eq(product_id))
        .first()
        .await
}

/// `$bookingProduct->available_from?->format('Y-m-d')`.
fn day(timestamp: Option<laravel::time::Timestamp>) -> laravel::Result<Value> {
    Ok(match timestamp {
        Some(timestamp) => local(timestamp)?.strftime("%Y-%m-%d").to_string().into(),
        None => Value::Null,
    })
}

/// `admin.sales.booking_product.config`: the booking product's availability, with its rental
/// prices, event tickets or table settings.
pub async fn config(Params(product_id): Params<u64>) -> laravel::Result<Json<Value>> {
    let Some(booking_product) = booking_product(product_id).await? else {
        return Ok(Json(json!({ "data": { "data": null } })));
    };

    let mut data = json!({
        "id": booking_product.id,
        "type": booking_product.r#type,
        "available_every_week": booking_product.available_every_week.unwrap_or(false),
        "available_from": day(booking_product.available_from)?,
        "available_to": day(booking_product.available_to)?,
        "calendar": slots::get_calendar_availability(&booking_product).await?,
    });

    match booking_product.r#type.as_str() {
        "rental" => {
            let rental_slot = BookingProductRentalSlot::query()
                .filter(BookingProductRentalSlot::booking_product_id.eq(booking_product.id))
                .first()
                .await?;

            data["rental_slot"] = json!({
                "renting_type": rental_slot.as_ref().map(|slot| slot.renting_type.clone()),
                "daily_price": rental_slot.as_ref().and_then(|slot| slot.daily_price.clone()),
                "hourly_price": rental_slot.as_ref().and_then(|slot| slot.hourly_price.clone()),
            });
        }
        "event" => {
            // `$bookingProduct->product?->getTypeInstance()?->getFinalPrice() ?? 0`.
            let base_price = match Product::find(booking_product.product_id).await? {
                Some(product) => type_instance(&product).final_price(None).await?,
                None => 0.0,
            };

            data["event_tickets"] = Value::Array(event_ticket::get_tickets(&booking_product, base_price).await?);
        }
        "table" => {
            let table_slot = BookingProductTableSlot::query()
                .filter(BookingProductTableSlot::booking_product_id.eq(booking_product.id))
                .first()
                .await?;

            // `guest_capacity` is not a column of `booking_product_table_slots`: Eloquent reads it
            // as `null`.
            data["table_slot"] = json!({
                "guest_capacity": null,
                "guest_limit": table_slot.as_ref().map(|slot| slot.guest_limit),
                "price_type": table_slot.as_ref().map(|slot| slot.price_type.clone()),
            });
        }
        _ => {}
    }

    Ok(Json(json!({ "data": { "data": data } })))
}

/// `admin.sales.booking_product.slots`: the slots the booking product offers on the requested
/// date.
pub async fn slots(Params(product_id): Params<u64>) -> laravel::Result<Json<Value>> {
    let booking_product = booking_product(product_id).await?;

    let Some(booking_product) =
        booking_product.filter(|booking_product| HELPED_TYPES.contains(&booking_product.r#type.as_str()))
    else {
        return Ok(Json(json!({ "data": { "data": [] } })));
    };

    // The helpers type `string $date`: PHP throws a TypeError without one.
    let core = core::current();
    let request = core.request();
    let date = request
        .input
        .get("date")
        .or_else(|| request.query.get("date"))
        .filter(|date| !date.is_null())
        .map(display)
        .ok_or_else(|| laravel::abort(500))?;

    Ok(Json(json!({
        "data": { "data": slots::get_slots_by_date(&booking_product, &date).await? },
    })))
}
