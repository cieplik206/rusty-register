//! Bagisto's `Webkul\BookingProduct` package: the slots, tickets and rentals a booking product
//! sells, and the bookings an order makes of them.

pub mod bookings;
pub mod cart;
pub mod event_ticket;
pub mod slots;

use laravel::time::{ToSpan, ZonedDateTime, civil};
use serde_json::Value;

use crate::models::booking_product::{
    BookingProduct, BookingProductAppointmentSlot, BookingProductDefaultSlot, BookingProductRentalSlot,
    BookingProductTableSlot,
};
use crate::support::php;

/// `BookingProductRepository::findOneByField('product_id', $productId)` (`getBookingProduct`).
pub async fn booking_product_of(product_id: u32) -> laravel::Result<Option<BookingProduct>> {
    BookingProduct::query()
        .filter(BookingProduct::product_id.eq(product_id))
        .order_by(BookingProduct::id)
        .first()
        .await
}

/// The slot row of a booking product's type (`$typeRepositories[$type]->findOneByField(..)`,
/// `$bookingProduct->default_slot`, `appointment_slot`, `table_slot`, `rental_slot`).
#[derive(Clone, Debug)]
pub enum TypeSlot {
    Default(BookingProductDefaultSlot),
    Appointment(BookingProductAppointmentSlot),
    Table(BookingProductTableSlot),
    Rental(BookingProductRentalSlot),
}

impl TypeSlot {
    /// The slot row of the booking product's type; events have none.
    pub async fn of(booking_product: &BookingProduct) -> laravel::Result<Option<Self>> {
        let id = booking_product.id;

        Ok(match booking_product.r#type.as_str() {
            "default" => BookingProductDefaultSlot::query()
                .filter(BookingProductDefaultSlot::booking_product_id.eq(id))
                .first()
                .await?
                .map(Self::Default),
            "appointment" => BookingProductAppointmentSlot::query()
                .filter(BookingProductAppointmentSlot::booking_product_id.eq(id))
                .first()
                .await?
                .map(Self::Appointment),
            "table" => BookingProductTableSlot::query()
                .filter(BookingProductTableSlot::booking_product_id.eq(id))
                .first()
                .await?
                .map(Self::Table),
            "rental" => BookingProductRentalSlot::query()
                .filter(BookingProductRentalSlot::booking_product_id.eq(id))
                .first()
                .await?
                .map(Self::Rental),
            _ => None,
        })
    }

    /// `$slot->slots`.
    pub fn slots(&self) -> &Value {
        let slots = match self {
            Self::Default(slot) => &slot.slots,
            Self::Appointment(slot) => &slot.slots,
            Self::Table(slot) => &slot.slots,
            Self::Rental(slot) => &slot.slots,
        };

        slots.as_ref().unwrap_or(&Value::Null)
    }

    /// `$slot->same_slot_all_days` (default slots have no such column).
    pub fn same_slot_all_days(&self) -> bool {
        match self {
            Self::Default(_) => false,
            Self::Appointment(slot) => slot.same_slot_all_days.unwrap_or(false),
            Self::Table(slot) => slot.same_slot_all_days.unwrap_or(false),
            Self::Rental(slot) => slot.same_slot_all_days.unwrap_or(false),
        }
    }

    /// `$slot->duration`, in minutes (rental slots have none).
    pub fn duration(&self) -> i64 {
        i64::from(match self {
            Self::Default(slot) => slot.duration.unwrap_or(0),
            Self::Appointment(slot) => slot.duration.unwrap_or(0),
            Self::Table(slot) => slot.duration,
            Self::Rental(_) => 0,
        })
    }

    /// `$slot->break_time`, in minutes.
    pub fn break_time(&self) -> i64 {
        i64::from(match self {
            Self::Default(slot) => slot.break_time.unwrap_or(0),
            Self::Appointment(slot) => slot.break_time.unwrap_or(0),
            Self::Table(slot) => slot.break_time,
            Self::Rental(_) => 0,
        })
    }

    /// The row as JSON, as its model serializes.
    pub fn to_json(&self) -> laravel::Result<Value> {
        Ok(match self {
            Self::Default(slot) => serde_json::to_value(slot)?,
            Self::Appointment(slot) => serde_json::to_value(slot)?,
            Self::Table(slot) => serde_json::to_value(slot)?,
            Self::Rental(slot) => serde_json::to_value(slot)?,
        })
    }
}

/// `empty($value)` of a decoded JSON value.
pub fn is_empty(value: &Value) -> bool {
    crate::product::data::is_empty(value)
}

/// `$array[$key]` of a decoded PHP array, a list or a map keyed by its indexes.
pub fn item(value: &Value, key: usize) -> Option<&Value> {
    match value {
        Value::Array(items) => items.get(key),
        Value::Object(map) => map.get(&key.to_string()),
        _ => None,
    }
}

/// `foreach ($array as $key => $value)` of a decoded PHP array.
pub fn entries(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        Value::Object(map) => map.iter().map(|(key, value)| (key.clone(), value)).collect(),
        _ => Vec::new(),
    }
}

/// The time a date starts in the application timezone
/// (`Carbon::createFromTimeString($date.' 00:00:00')`).
pub fn start_of(date: civil::Date) -> laravel::Result<ZonedDateTime> {
    Ok(date.in_tz(&php::timezone())?)
}

/// `Carbon::createFromTimeString($date.' 00:00:00')` of a `Y-m-d` string; an empty one (the
/// date picker before a pick) leaves Carbon at today's midnight.
pub fn parse_day(date: &str) -> laravel::Result<ZonedDateTime> {
    if date.trim().is_empty() {
        return start_of(php::now().date());
    }

    let date: civil::Date = date
        .trim()
        .get(..10)
        .unwrap_or(date)
        .parse()
        .map_err(|_| laravel::Error::msg(format!("Could not parse '{date}': Failed to parse time string")))?;

    start_of(date)
}

/// `Carbon::createFromTimeString('2080-01-01 00:00:00')`, where open availability ends.
pub fn far_future() -> laravel::Result<ZonedDateTime> {
    start_of(civil::date(2080, 1, 1))
}

/// `Carbon::createFromTimestamp($timestamp)` in the application timezone.
pub fn from_timestamp(timestamp: i64) -> laravel::Result<ZonedDateTime> {
    Ok(laravel::time::Timestamp::from_second(timestamp)?.in_tz(&php::timezone())?)
}

/// A booking product's stored date as Carbon reads it. Bagisto writes the wall-clock time the
/// admin entered, in the application timezone, to a zoneless `datetime` column, which the model
/// reads as if it were UTC; the same wall-clock time is placed back in the application timezone.
pub fn local(timestamp: laravel::time::Timestamp) -> laravel::Result<ZonedDateTime> {
    Ok(timestamp.in_tz("UTC")?.datetime().in_tz(&php::timezone())?)
}

/// `$bookingProduct->available_to->timestamp` and kin: the stored date's moment.
pub fn instant(timestamp: laravel::time::Timestamp) -> laravel::Result<laravel::time::Timestamp> {
    Ok(local(timestamp)?.timestamp())
}

/// `$time->addMinutes($minutes)`.
pub fn add_minutes(time: &ZonedDateTime, minutes: i64) -> laravel::Result<ZonedDateTime> {
    Ok(time.checked_add(minutes.minutes())?)
}

/// `$time->getTimestamp()`.
pub fn timestamp(time: &ZonedDateTime) -> i64 {
    time.timestamp().as_second()
}

/// PHP's `(int)` of a decoded value: its leading integer, `0` without one.
pub fn int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64),
        Value::String(text) => {
            let text = text.trim();
            let digits: String = text
                .chars()
                .enumerate()
                .take_while(|(index, character)| character.is_ascii_digit() || (*index == 0 && *character == '-'))
                .map(|(_, character)| character)
                .collect();
            digits.parse().unwrap_or(0)
        }
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}

/// The minutes after midnight of an `H:i` time (`$chunks[0] * 60 + $chunks[1]`).
pub fn minutes_of(time: &str) -> i64 {
    let mut chunks = time.split(':');
    let hours = chunks.next().map_or(0, |hours| int(&Value::String(hours.to_owned())));
    let minutes = chunks
        .next()
        .map_or(0, |minutes| int(&Value::String(minutes.to_owned())));

    hours * 60 + minutes
}
