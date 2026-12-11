//! `Webkul\Shop\Http\Controllers\BookingProductController`: the slots a booking product offers on a
//! date.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::input;
use crate::models::booking_product::BookingProduct;
use crate::support::core::config::display;

/// `$this->bookingHelpers[$bookingProduct->type]->getSlotsByDate($bookingProduct, $date)`.
async fn slots_by_date(booking_product: &BookingProduct, date: Option<String>) -> laravel::Result<Value> {
    // The helpers type `string $date`: PHP throws a TypeError without one.
    let date = date.ok_or_else(|| laravel::abort(500))?;

    crate::booking_product::slots::get_slots_by_date(booking_product, &date).await
}

/// `shop.booking_product.slots.index`.
pub async fn index(Params(id): Params<u32>) -> laravel::Result<Response> {
    // PHP reads `->type` of the missing product, an error.
    let booking_product = BookingProduct::find(id).await?.ok_or_else(|| laravel::abort(500))?;

    let date = match &input()["date"] {
        Value::Null => None,
        value => Some(display(value)),
    };

    let slots = slots_by_date(&booking_product, date).await?;

    Ok(Json(json!({ "data": slots })).into_response())
}
