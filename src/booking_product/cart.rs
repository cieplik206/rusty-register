//! Port of `Webkul\Product\Type\Booking`'s cart behaviour and the cart checks of
//! `Webkul\BookingProduct\Helpers\Booking` and its type helpers (`TableSlot`, `RentalSlot`,
//! `EventTicket`): what a booking adds to the cart, whether its slot is still free, and its price.

use laravel::model::update;
use laravel::time::ToSpan;
use serde_json::{Value, json};

use super::event_ticket::{find_ticket, float, is_in_sale, ticket_translation};
use super::slots::{day_bounds, get_slots_by_date, is_slot_expired as slot_missing};
use super::{
    TypeSlot, booking_product_of, entries, far_future, from_timestamp, instant, int, is_empty, local, timestamp,
};
use crate::models::booking_product::{Booking, BookingProduct, BookingProductRentalSlot, BookingProductTableSlot};
use crate::models::checkout::{Cart, CartItem};
use crate::models::sales::OrderItem;
use crate::product::type_instance::{
    CartItemValidationResult, CartRequestRefused, InsufficientProductInventory, TypeInstance, decimal,
    is_cart_item_inactive,
};
use crate::support::core::{self, config::display};
use crate::support::php;
use crate::support::translator::trans;

fn refused(key: &str) -> laravel::Error {
    CartRequestRefused {
        message: trans(key, &[]),
    }
    .into()
}

fn insufficient(message: String) -> laravel::Error {
    InsufficientProductInventory { message }.into()
}

/// Port of `Booking::prepareForCart`: the cart lines of the booking request, an event's one line
/// per ticket asked for, once its slot is known to be free, with the booking's own prices added.
pub async fn prepare_for_cart(instance: &TypeInstance, cart: &Cart, data: Value) -> laravel::Result<Vec<Value>> {
    if is_empty(&data["booking"]) {
        return Err(refused("shop::app.products.booking.cart.integrity.missing-options"));
    }

    let booking_product = booking_product_of(instance.product.id)
        .await?
        .ok_or_else(|| laravel::Error::msg("The booking product has no booking."))?;

    let products = match booking_product.r#type.as_str() {
        "rental" => {
            let slot = &data["booking"]["slot"];

            if slot.get("from").is_some_and(|from| !from.is_null())
                && slot.get("to").is_some_and(|to| !to.is_null())
                && int(&slot["to"]) - int(&slot["from"]) < 3600
            {
                return Err(refused(
                    "shop::app.products.booking.cart.integrity.select-hourly-duration",
                ));
            }

            instance.prepare_own_line(cart, data).await?
        }
        "event" => {
            let available_to = booking_product.available_to.map(instant).transpose()?;

            if available_to.is_none_or(|available_to| laravel::now().timestamp() > available_to) {
                return Err(refused("shop::app.products.booking.cart.integrity.event.expired"));
            }

            let filtered: Vec<(String, Value)> = entries(&data["booking"]["qty"])
                .into_iter()
                .filter(|(_, qty)| int(qty) > 0)
                .map(|(ticket_id, qty)| (ticket_id, qty.clone()))
                .collect();

            if filtered.is_empty() {
                return Err(refused("shop::app.products.booking.cart.integrity.missing-options"));
            }

            let slot = format!(
                "{}-{}",
                booking_product
                    .available_from
                    .map(instant)
                    .transpose()?
                    .map_or(0, |from| from.as_second()),
                available_to.map_or(0, |to| to.as_second())
            );

            let mut lines = Vec::new();

            for (ticket_id, qty) in filtered {
                let mut ticket_data = data.clone();
                ticket_data["quantity"] = json!(int(&qty));
                ticket_data["booking"]["ticket_id"] = json!(ticket_id);
                ticket_data["booking"]["slot"] = json!(slot);

                lines.extend(instance.prepare_own_line(cart, ticket_data).await?);
            }

            lines
        }
        _ => instance.prepare_own_line(cart, data).await?,
    };

    if !is_slot_available(&booking_product, &products).await? {
        if booking_product.r#type == "event" {
            for product in &products {
                if is_item_have_quantity_of(&booking_product, product).await? {
                    continue;
                }

                let ticket = find_ticket(&booking_product, &product["additional"]["booking"]["ticket_id"]).await?;

                let ticket_name = match &ticket {
                    Some(ticket) => ticket_translation(ticket).await?.0.unwrap_or_default(),
                    None => String::new(),
                };

                let available = available_ticket_quantity(&booking_product, product).await?;

                let message = if available > 0 {
                    trans(
                        "shop::app.products.booking.cart.integrity.event.ticket-exceeds-available",
                        &[("ticket", &ticket_name), ("qty", &available.to_string())],
                    )
                } else {
                    trans(
                        "shop::app.products.booking.cart.integrity.event.ticket-sold-out",
                        &[("ticket", &ticket_name)],
                    )
                };

                return Err(insufficient(message));
            }
        }

        let key = match booking_product.r#type.as_str() {
            "rental" => "shop::app.products.booking.cart.integrity.rental-unavailable",
            _ => "shop::app.products.booking.cart.integrity.inventory-warning",
        };

        return Err(insufficient(trans(key, &[])));
    }

    add_additional_prices(&booking_product, products).await
}

/// Port of `Booking::compareOptions`: whether two booking requests are for the same slot, ticket
/// or rental of the product.
pub fn compare_options(product_id: u32, options1: &Value, options2: &Value) -> bool {
    if i64::from(product_id) != int(&options2["product_id"]) {
        return false;
    }

    let (Some(booking1), Some(booking2)) = (set(&options1["booking"]), set(&options2["booking"])) else {
        return false;
    };

    if let (Some(ticket1), Some(ticket2)) = (set(&booking1["ticket_id"]), set(&booking2["ticket_id"])) {
        return ticket1 == ticket2;
    }

    if let (Some(from1), Some(from2), Some(to1), Some(to2)) = (
        set(&booking1["date_from"]),
        set(&booking2["date_from"]),
        set(&booking1["date_to"]),
        set(&booking2["date_to"]),
    ) {
        return from1 == from2 && to1 == to2 && booking1["renting_type"] == booking2["renting_type"];
    }

    if let (Some(from1), Some(from2), Some(to1), Some(to2)) = (
        set(&booking1["slot"]["from"]),
        set(&booking2["slot"]["from"]),
        set(&booking1["slot"]["to"]),
        set(&booking2["slot"]["to"]),
    ) {
        return display(from1) == display(from2) && display(to1) == display(to2);
    }

    if let (Some(date1), Some(date2), Some(slot1), Some(slot2)) = (
        set(&booking1["date"]),
        set(&booking2["date"]),
        set(&booking1["slot"]),
        set(&booking2["slot"]),
    ) {
        return date1 == date2 && display(slot1) == display(slot2);
    }

    false
}

/// `isset($value)`.
fn set(value: &Value) -> Option<&Value> {
    (!value.is_null()).then_some(value)
}

/// Port of `Booking::getCartItemOptions`: the request with the attributes its cart line shows.
pub async fn get_cart_item_options(mut data: Value) -> laravel::Result<Value> {
    let product_id = u32::try_from(int(&data["product_id"])).unwrap_or(0);

    if let Some(booking_product) = booking_product_of(product_id).await? {
        data["attributes"] = Value::Array(booking_attributes(&booking_product, &data).await?);
    }

    Ok(data)
}

fn attribute(name: &str, label: Value) -> Value {
    json!({
        "attribute_name": trans(name, &[]),
        "option_id": 0,
        "option_label": label,
    })
}

/// A time as the cart shows it, in the application timezone (`d F, Y h:i A`).
fn shown(time: &laravel::time::ZonedDateTime) -> String {
    php::date("d F, Y h:i A", time)
}

/// `getBookingAttributes`: the booking's attributes by its type.
async fn booking_attributes(booking_product: &BookingProduct, data: &Value) -> laravel::Result<Vec<Value>> {
    let booking = &data["booking"];
    let location = booking_product
        .location
        .as_deref()
        .filter(|location| !location.is_empty());
    let mut attributes = Vec::new();

    match booking_product.r#type.as_str() {
        "event" => {
            let ticket = find_ticket(booking_product, &booking["ticket_id"]).await?;
            let when = |timestamp: Option<laravel::time::Timestamp>| -> laravel::Result<String> {
                Ok(shown(&match timestamp {
                    Some(timestamp) => local(timestamp)?,
                    None => php::now(),
                }))
            };

            attributes.push(attribute(
                "shop::app.products.booking.cart.event-from",
                json!(when(booking_product.available_from)?),
            ));
            attributes.push(attribute(
                "shop::app.products.booking.cart.event-till",
                json!(when(booking_product.available_to)?),
            ));

            if let Some(location) = location {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.booking-location",
                    json!(location),
                ));
            }

            let name = match &ticket {
                Some(ticket) => ticket_translation(ticket).await?.0.unwrap_or_default(),
                None => String::new(),
            };

            attributes.push(attribute("shop::app.products.booking.cart.event-ticket", json!(name)));
        }
        "rental" => {
            let renting_type = match set(&booking["renting_type"]) {
                Some(renting_type) => display(renting_type),
                None => rental_slot(booking_product)
                    .await?
                    .map(|slot| slot.renting_type)
                    .unwrap_or_default(),
            };

            let (from, to) = if renting_type == "daily" {
                (
                    php::date("d F, Y", &day_bounds(&display(&booking["date_from"]), false)?),
                    php::date("d F, Y", &day_bounds(&display(&booking["date_to"]), false)?),
                )
            } else {
                (
                    shown(&from_timestamp(int(&booking["slot"]["from"]))?),
                    shown(&from_timestamp(int(&booking["slot"]["to"]))?),
                )
            };

            attributes.push(attribute("shop::app.products.booking.cart.rent-from", json!(from)));
            attributes.push(attribute("shop::app.products.booking.cart.rent-till", json!(to)));

            if let Some(location) = location {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.booking-location",
                    json!(location),
                ));
            }

            attributes.push(attribute(
                "shop::app.products.booking.cart.rent-type",
                json!(trans(&format!("shop::app.products.booking.cart.{renting_type}"), &[])),
            ));
        }
        "table" => {
            let (from, to) = slot_bounds(&booking["slot"])?;
            let table_slot = table_slot(booking_product).await?;

            attributes.push(attribute(
                "shop::app.products.booking.cart.booking-from",
                json!(iso_shown(&from)),
            ));
            attributes.push(attribute(
                "shop::app.products.booking.cart.booking-till",
                json!(iso_shown(&to)),
            ));

            if let Some(location) = location {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.booking-location",
                    json!(location),
                ));
            }

            if let Some(table_slot) = table_slot {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.charged-per",
                    json!(if table_slot.price_type == "table" {
                        trans("shop::app.products.booking.cart.per-table", &[])
                    } else {
                        trans("shop::app.products.booking.cart.per-guest", &[])
                    }),
                ));

                if table_slot.price_type == "table" && table_slot.guest_limit != 0 {
                    attributes.push(attribute(
                        "shop::app.products.booking.cart.guest-limit",
                        json!(table_slot.guest_limit),
                    ));
                }
            }

            if !is_empty(&booking["note"]) {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.special-note",
                    booking["note"].clone(),
                ));
            }
        }
        _ => {
            let (from, to) = slot_bounds(&booking["slot"])?;

            attributes.push(attribute(
                "shop::app.products.booking.cart.booking-from",
                json!(shown(&from)),
            ));
            attributes.push(attribute(
                "shop::app.products.booking.cart.booking-till",
                json!(shown(&to)),
            ));

            if let Some(location) = location {
                attributes.push(attribute(
                    "shop::app.products.booking.cart.booking-location",
                    json!(location),
                ));
            }
        }
    }

    Ok(attributes)
}

/// The two times of a `from-to` slot (`explode('-', $slot)`).
fn slot_bounds(slot: &Value) -> laravel::Result<(laravel::time::ZonedDateTime, laravel::time::ZonedDateTime)> {
    let slot = display(slot);
    let mut timestamps = slot.split('-');
    let from = int(&json!(timestamps.next().unwrap_or_default()));
    let to = int(&json!(timestamps.next().unwrap_or_default()));

    Ok((from_timestamp(from)?, from_timestamp(to)?))
}

/// Carbon's `isoFormat('Do MMM, YYYY h:mm A')`.
fn iso_shown(time: &laravel::time::ZonedDateTime) -> String {
    let day = time.day();
    let suffix = match (day % 10, day % 100) {
        (1, 11) | (2, 12) | (3, 13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };

    format!("{day}{suffix} {}", php::date("M, Y g:i A", time))
}

async fn rental_slot(booking_product: &BookingProduct) -> laravel::Result<Option<BookingProductRentalSlot>> {
    Ok(match TypeSlot::of(booking_product).await? {
        Some(TypeSlot::Rental(slot)) => Some(slot),
        _ => None,
    })
}

async fn table_slot(booking_product: &BookingProduct) -> laravel::Result<Option<BookingProductTableSlot>> {
    Ok(match TypeSlot::of(booking_product).await? {
        Some(TypeSlot::Table(slot)) => Some(slot),
        _ => None,
    })
}

/// Port of `Booking::isSlotAvailable` of the type helper: whether every line's slot is free.
async fn is_slot_available(booking_product: &BookingProduct, products: &[Value]) -> laravel::Result<bool> {
    for product in products {
        if !is_item_have_quantity_of(booking_product, product).await? {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Port of `Booking::isItemHaveQuantity` (`$product->getTypeInstance()->isItemHaveQuantity($item)`)
/// for a cart item of a booking product.
pub async fn is_item_have_quantity(item: &CartItem) -> laravel::Result<bool> {
    let Some(booking_product) = booking_product_of(item.product_id).await? else {
        return Ok(false);
    };

    let item = json!({
        "product_id": item.product_id,
        "quantity": item.quantity,
        "additional": item.additional.clone().unwrap_or(Value::Null),
    });

    is_item_have_quantity_of(&booking_product, &item).await
}

/// `isItemHaveQuantity($cartItem)` of the booking product's type helper, over a cart line
/// (`product_id`, `quantity` and `additional`).
async fn is_item_have_quantity_of(booking_product: &BookingProduct, item: &Value) -> laravel::Result<bool> {
    let quantity = int(&item["quantity"]);
    let booking = &item["additional"]["booking"];

    match booking_product.r#type.as_str() {
        "event" => {
            let Some(ticket) = find_ticket(booking_product, &booking["ticket_id"]).await? else {
                return Ok(false);
            };

            Ok(i64::from(ticket.qty.unwrap_or(0)) - booked_quantity(booking_product, item).await? >= quantity)
        }
        "table" => {
            // PHP reads `$tableSlot->price_type` of a missing slot, an error.
            let table_slot = table_slot(booking_product)
                .await?
                .ok_or_else(|| laravel::Error::msg("Attempt to read property \"price_type\" on null"))?;

            let min_allowed_date = php::date(
                "Y-m-d",
                &php::now().checked_add(i64::from(table_slot.prevent_scheduling_before).days())?,
            );

            if let Some(date) = set(&booking["date"]).map(display)
                && !date.is_empty()
                && date < min_allowed_date
            {
                return Ok(false);
            }

            let mut booked = booked_quantity(booking_product, item).await?;
            let mut requested = quantity;

            if table_slot.price_type == "table" {
                let multiplier = i64::from(table_slot.guest_limit);

                requested *= multiplier;
                booked *= multiplier;
            }

            Ok(i64::from(booking_product.qty.unwrap_or(0)) - booked >= requested
                && !is_slot_expired(booking_product, item).await?)
        }
        _ => Ok(
            i64::from(booking_product.qty.unwrap_or(0)) - booked_quantity(booking_product, item).await? >= quantity
                && !is_slot_expired(booking_product, item).await?,
        ),
    }
}

/// `EventTicket::getAvailableTicketQuantity`.
async fn available_ticket_quantity(booking_product: &BookingProduct, item: &Value) -> laravel::Result<i64> {
    let Some(ticket) = find_ticket(booking_product, &item["additional"]["booking"]["ticket_id"]).await? else {
        return Ok(0);
    };

    Ok((i64::from(ticket.qty.unwrap_or(0)) - booked_quantity(booking_product, item).await?).max(0))
}

/// `isSlotExpired($cartItem)` of the type helper.
async fn is_slot_expired(booking_product: &BookingProduct, item: &Value) -> laravel::Result<bool> {
    let booking = &item["additional"]["booking"];

    if booking_product.r#type != "rental" {
        return slot_missing(booking_product, booking).await;
    }

    // `RentalSlot::isSlotExpired`.
    if set(&booking["date"]).is_some() {
        let intervals = get_slots_by_date(booking_product, &display(&booking["date"])).await?;

        let requested_from = int(&booking["slot"]["from"]);
        let requested_to = int(&booking["slot"]["to"]);

        if requested_to <= requested_from {
            return Ok(true);
        }

        for (_, interval) in entries(&intervals) {
            let sub_slots = entries(&interval["slots"]);

            let has_from = sub_slots
                .iter()
                .any(|(_, slot)| int(&slot["from_timestamp"]) == requested_from);
            let has_to = sub_slots
                .iter()
                .any(|(_, slot)| int(&slot["to_timestamp"]) == requested_to);

            if has_from && has_to {
                return Ok(false);
            }
        }

        return Ok(true);
    }

    let requested_from_date = day_bounds(&display(&booking["date_from"]), false)?;
    let requested_to_date = day_bounds(&display(&booking["date_to"]), true)?;

    let every_week = booking_product.available_every_week.unwrap_or(false);

    let available_from = match booking_product.available_from.filter(|_| !every_week) {
        Some(from) => local(from)?.start_of_day()?,
        None => php::now().start_of_day()?,
    };
    let available_to = match booking_product.available_to.filter(|_| !every_week) {
        Some(to) => local(to)?.start_of_day()?.checked_add(1.day())?,
        None => far_future()?,
    };

    Ok(requested_to_date <= requested_from_date
        || requested_from_date < available_from
        || requested_from_date > available_to
        || requested_to_date < available_from
        || requested_to_date > available_to)
}

/// `getBookedQuantity($data)` of the type helper: how many of the slot, rental period or ticket
/// the orders hold, less what was canceled or refunded.
async fn booked_quantity(booking_product: &BookingProduct, item: &Value) -> laravel::Result<i64> {
    let booking = &item["additional"]["booking"];
    let product_id = u32::try_from(int(&item["product_id"])).unwrap_or(0);

    let query = Booking::query().filter(Booking::product_id.eq(Some(product_id)));

    let bookings = match booking_product.r#type.as_str() {
        "event" => {
            let ticket_id = u64::try_from(int(&booking["ticket_id"])).unwrap_or(0);

            query
                .filter(Booking::booking_product_event_ticket_id.eq(Some(ticket_id)))
                .get()
                .await?
        }
        "rental" => {
            let renting_type = match set(&booking["renting_type"]) {
                Some(renting_type) => display(renting_type),
                None => rental_slot(booking_product)
                    .await?
                    .map(|slot| slot.renting_type)
                    .unwrap_or_default(),
            };

            let (from, to) = if renting_type == "daily" {
                (
                    timestamp(&day_bounds(&display(&booking["date_from"]), false)?),
                    timestamp(&day_bounds(&display(&booking["date_to"]), true)?),
                )
            } else {
                (int(&booking["slot"]["from"]), int(&booking["slot"]["to"]))
            };

            let from = i32::try_from(from).unwrap_or(i32::MAX);
            let to = i32::try_from(to).unwrap_or(i32::MAX);

            query
                .filter(
                    (Booking::from.ge(Some(from)) & Booking::from.le(Some(to)))
                        | (Booking::to.ge(Some(from)) & Booking::to.le(Some(to))),
                )
                .get()
                .await?
        }
        _ => {
            let slot = display(&booking["slot"]);
            let mut timestamps = slot.split('-');
            let from = i32::try_from(int(&json!(timestamps.next().unwrap_or_default()))).unwrap_or(0);
            let to = i32::try_from(int(&json!(timestamps.next().unwrap_or_default()))).unwrap_or(0);

            query
                .filter(Booking::from.eq(Some(from)))
                .filter(Booking::to.eq(Some(to)))
                .get()
                .await?
        }
    };

    let mut total = 0;

    for booking in bookings {
        let Some(order_item_id) = booking.order_item_id else {
            continue;
        };

        if let Some(order_item) = OrderItem::find(order_item_id).await? {
            total += i64::from(
                order_item.qty_ordered.unwrap_or(0)
                    - order_item.qty_canceled.unwrap_or(0)
                    - order_item.qty_refunded.unwrap_or(0),
            );
        }
    }

    Ok(total)
}

/// `addAdditionalPrices($products)` of the type helper: a rental's rent and an event's ticket
/// prices added to the lines.
async fn add_additional_prices(
    booking_product: &BookingProduct,
    mut products: Vec<Value>,
) -> laravel::Result<Vec<Value>> {
    let core = core::load().await?;

    match booking_product.r#type.as_str() {
        "rental" => {
            let Some(first) = products.first_mut() else {
                return Ok(products);
            };

            let price = core
                .convert_price(
                    rental_price(booking_product, &first["additional"]["booking"]).await?,
                    None,
                )
                .await?;
            let quantity = number(&first["quantity"]);

            add(first, "price", price);
            add(first, "base_price", price);
            add(first, "total", price * quantity);
            add(first, "base_total", price * quantity);
        }
        "event" => {
            for product in &mut products {
                let Some(ticket) = find_ticket(booking_product, &product["additional"]["booking"]["ticket_id"]).await?
                else {
                    continue;
                };

                let price = if is_in_sale(&ticket) {
                    float(ticket.special_price.as_ref())
                } else {
                    float(ticket.price.as_ref())
                };

                let converted = core.convert_price(price, None).await?;
                let quantity = number(&product["quantity"]);

                add(product, "price", converted);
                add(product, "base_price", price);
                add(product, "total", converted * quantity);
                add(product, "base_total", price * quantity);
            }
        }
        _ => {}
    }

    Ok(products)
}

fn number(value: &Value) -> f64 {
    crate::product::data::to_number(value).unwrap_or(0.0)
}

/// `$line[$key] += $amount`.
fn add(line: &mut Value, key: &str, amount: f64) {
    line[key] = json!(number(&line[key]) + amount);
}

/// The rent of a rental booking: its days at the daily price, or its whole hours at the hourly
/// price.
async fn rental_price(booking_product: &BookingProduct, booking: &Value) -> laravel::Result<f64> {
    let Some(slot) = rental_slot(booking_product).await? else {
        return Ok(0.0);
    };

    let renting_type = match set(&booking["renting_type"]) {
        Some(renting_type) => display(renting_type),
        None => slot.renting_type.clone(),
    };

    Ok(if renting_type == "daily" {
        let from = day_bounds(&display(&booking["date_from"]), false)?;
        let to = day_bounds(&display(&booking["date_to"]), true)?;
        let days = (timestamp(&to) - timestamp(&from)).abs() / 86_400;

        float(slot.daily_price.as_ref()) * days as f64
    } else {
        let hours = (int(&booking["slot"]["to"]) - int(&booking["slot"]["from"])).abs() / 3_600;

        float(slot.hourly_price.as_ref()) * hours as f64
    })
}

/// Port of `Booking::validateCartItem` and the type helpers' `validateCartItem`: flags an inactive
/// item, else reprices it, a rental with its rent and an event with its ticket.
pub async fn validate_cart_item(instance: &TypeInstance, item: &CartItem) -> laravel::Result<CartItemValidationResult> {
    let mut result = CartItemValidationResult::default();

    if is_cart_item_inactive(item).await? {
        result.item_inactive = true;

        return Ok(result);
    }

    let Some(booking_product) = booking_product_of(item.product_id).await? else {
        result.cart_invalid = true;

        return Ok(result);
    };

    let quantity = i32::try_from(item.quantity).unwrap_or(i32::MAX);
    let mut price = instance.final_price(Some(quantity)).await?;
    let additional = item.additional.clone().unwrap_or(Value::Null);
    let booking = &additional["booking"];

    match booking_product.r#type.as_str() {
        "rental" => {
            let renting_type = match set(&booking["renting_type"]) {
                Some(renting_type) => display(renting_type),
                None => rental_slot(&booking_product)
                    .await?
                    .map(|slot| slot.renting_type)
                    .unwrap_or_default(),
            };

            let complete = if renting_type == "daily" {
                set(&booking["date_from"]).is_some() && set(&booking["date_to"]).is_some()
            } else {
                set(&booking["slot"]["from"]).is_some() && set(&booking["slot"]["to"]).is_some()
            };

            if !complete {
                result.item_inactive = true;

                return Ok(result);
            }

            price += rental_price(&booking_product, booking).await?;
        }
        "event" => {
            let Some(ticket) = find_ticket(&booking_product, &booking["ticket_id"]).await? else {
                result.item_inactive = true;

                return Ok(result);
            };

            price += if is_in_sale(&ticket) {
                float(ticket.special_price.as_ref())
            } else {
                float(ticket.price.as_ref())
            };
        }
        _ => {}
    }

    if price == item.base_price.to_f64().unwrap_or_default() {
        return Ok(result);
    }

    let core = core::load().await?;
    let quantity = f64::from(item.quantity);
    let converted = core.convert_price(price, None).await?;
    let total = core.convert_price(price * quantity, None).await?;

    let mut item = item.clone();
    update!(item {
        base_price: decimal(price),
        price: decimal(converted),
        base_total: decimal(price * quantity),
        total: decimal(total),
    })
    .await?;

    Ok(result)
}

/// Port of `Booking::isSaleable` over the loaded booking: active, not past its availability, with
/// a ticket left for an event, any appointment, and stock for the rest.
pub fn is_saleable(status: bool, booking: Option<&LoadedBooking>) -> bool {
    if !status {
        return false;
    }

    let Some(booking) = booking else {
        return false;
    };

    if booking
        .booking_product
        .available_to
        .and_then(|available_to| instant(available_to).ok())
        .is_some_and(|available_to| laravel::now().timestamp() > available_to)
    {
        return false;
    }

    match booking.booking_product.r#type.as_str() {
        "event" => booking.ticket_quantities.iter().any(|qty| *qty > 0),
        "appointment" => true,
        _ => booking.booking_product.qty.unwrap_or(0) > 0,
    }
}

/// A booking product with what its type's saleability reads.
#[derive(Clone, Debug)]
pub struct LoadedBooking {
    pub booking_product: BookingProduct,
    /// `$bookingProduct->event_tickets->pluck('qty')`.
    pub ticket_quantities: Vec<i32>,
}

impl LoadedBooking {
    /// The product's booking, if any.
    pub async fn of(product_id: u32) -> laravel::Result<Option<Self>> {
        let Some(booking_product) = booking_product_of(product_id).await? else {
            return Ok(None);
        };

        let ticket_quantities = if booking_product.r#type == "event" {
            super::event_ticket::event_tickets(&booking_product)
                .await?
                .iter()
                .map(|ticket| ticket.qty.unwrap_or(0))
                .collect()
        } else {
            Vec::new()
        };

        Ok(Some(Self {
            booking_product,
            ticket_quantities,
        }))
    }
}

/// Port of `Booking::getCheapestBookingExtras`: the least a booking adds to the product's price,
/// before and after any ticket's special price; `None` when the type adds nothing computable.
pub async fn cheapest_booking_extras(booking_product: &BookingProduct) -> laravel::Result<Option<(f64, f64)>> {
    match booking_product.r#type.as_str() {
        "event" => super::event_ticket::cheapest_ticket_extras(booking_product).await,
        "rental" => {
            let Some(slot) = rental_slot(booking_product).await? else {
                return Ok(None);
            };

            let rates: Vec<f64> = [float(slot.hourly_price.as_ref()), float(slot.daily_price.as_ref())]
                .into_iter()
                .filter(|rate| *rate > 0.0)
                .collect();

            Ok(rates.into_iter().reduce(f64::min).map(|min| (min, min)))
        }
        _ => Ok(None),
    }
}

/// Port of `Booking::haveDiscount` beyond the indexed prices: an event with a ticket on sale.
pub async fn has_ticket_on_sale(product_id: u32) -> laravel::Result<bool> {
    let Some(booking_product) = booking_product_of(product_id).await? else {
        return Ok(false);
    };

    if booking_product.r#type != "event" {
        return Ok(false);
    }

    Ok(super::event_ticket::event_tickets(&booking_product)
        .await?
        .iter()
        .any(is_in_sale))
}
