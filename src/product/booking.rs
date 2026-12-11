//! Port of `Webkul\Product\Type\Booking::update`'s booking settings and of
//! `Webkul\BookingProduct\Repositories\BookingProductRepository` (`create`, `update` and their slot
//! helpers) with `BookingProductEventTicketRepository::saveEventTickets`.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

use super::data::is_empty;
use crate::support::core::config::{display, is_truthy};
use crate::support::core::repositories::{fill, locales};
use crate::support::translator;

/// `BookingProduct::$fillable`.
const BOOKING_FILLABLE: [&str; 9] = [
    "location",
    "show_location",
    "type",
    "qty",
    "available_every_week",
    "available_from",
    "available_to",
    "allow_cancellation",
    "product_id",
];

/// `BookingProductEventTicket::$fillable`.
const TICKET_FILLABLE: [&str; 6] = [
    "price",
    "qty",
    "special_price",
    "special_price_from",
    "special_price_to",
    "booking_product_id",
];

/// The slot table and `$fillable` of each booking type but `event`.
fn slot_table(booking_type: &str) -> Option<(&'static str, &'static [&'static str])> {
    Some(match booking_type {
        "default" => (
            "booking_product_default_slots",
            &[
                "booking_type",
                "duration",
                "break_time",
                "slots",
                "allow_slot_overlap",
                "booking_product_id",
            ],
        ),
        "appointment" => (
            "booking_product_appointment_slots",
            &[
                "duration",
                "break_time",
                "same_slot_all_days",
                "slots",
                "allow_slot_overlap",
                "booking_product_id",
            ],
        ),
        "rental" => (
            "booking_product_rental_slots",
            &[
                "renting_type",
                "daily_price",
                "hourly_price",
                "same_slot_all_days",
                "slots",
                "booking_product_id",
            ],
        ),
        "table" => (
            "booking_product_table_slots",
            &[
                "price_type",
                "guest_limit",
                "duration",
                "break_time",
                "prevent_scheduling_before",
                "same_slot_all_days",
                "slots",
                "allow_slot_overlap",
                "booking_product_id",
            ],
        ),
        _ => return None,
    })
}

/// The booking types, as `$typeRepositories` lists them.
const BOOKING_TYPES: [&str; 5] = ["default", "appointment", "event", "rental", "table"];

/// A key of a PHP array: integer-like keys are integers.
#[derive(Clone, Debug, PartialEq)]
enum Key {
    Int(i64),
    Str(String),
}

impl Key {
    fn parse(key: &str) -> Self {
        match key.parse::<i64>() {
            Ok(index) if index.to_string() == key => Self::Int(index),
            _ => Self::Str(key.to_owned()),
        }
    }
}

impl std::fmt::Display for Key {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Int(index) => write!(formatter, "{index}"),
            Self::Str(key) => formatter.write_str(key),
        }
    }
}

/// A PHP array: its entries in order.
type PhpArray = Vec<(Key, Value)>;

/// The entries of an array or object as PHP sees the array it decodes to.
fn entries(value: &Value) -> PhpArray {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (Key::Int(i64::try_from(index).unwrap_or_default()), item.clone()))
            .collect(),
        Value::Object(map) => map.iter().map(|(key, item)| (Key::parse(key), item.clone())).collect(),
        _ => Vec::new(),
    }
}

/// The array as `json_encode` writes it: a list when its keys run from 0, an object otherwise.
fn to_json(array: PhpArray) -> Value {
    let is_list = array
        .iter()
        .enumerate()
        .all(|(index, (key, _))| *key == Key::Int(i64::try_from(index).unwrap_or_default()));

    if is_list {
        Value::Array(array.into_iter().map(|(_, value)| value).collect())
    } else {
        Value::Object(array.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }
}

/// `$array[$key] = $value`.
fn set(array: &mut PhpArray, key: Key, value: Value) {
    match array.iter_mut().find(|(existing, _)| *existing == key) {
        Some(entry) => entry.1 = value,
        None => array.push((key, value)),
    }
}

/// `array_merge($first, $second)`: integer keys renumbered, string keys overwritten.
fn array_merge(first: PhpArray, second: PhpArray) -> PhpArray {
    let mut merged: PhpArray = Vec::new();
    let mut next = 0;

    for (key, value) in first.into_iter().chain(second) {
        match key {
            Key::Int(_) => {
                merged.push((Key::Int(next), value));
                next += 1;
            }
            key @ Key::Str(_) => set(&mut merged, key, value),
        }
    }

    merged
}

/// Whether `$data[$key]` is set: present and not null.
fn isset(data: &Value, key: &str) -> bool {
    data.get(key).is_some_and(|value| !value.is_null())
}

/// `Carbon::createFromTimeString($time)->getTimestamp()` within a day: the seconds since midnight.
fn seconds_of(time: &Value) -> laravel::Result<i64> {
    let text = display(time);
    let mut parts = text.trim().split(':');

    let mut component = |limit: i64| -> Option<i64> {
        match parts.next() {
            None => Some(0),
            Some(part) => part
                .trim()
                .parse::<i64>()
                .ok()
                .filter(|value| (0..limit).contains(value)),
        }
    };

    match (component(24), component(60), component(60)) {
        (Some(hours), Some(minutes), Some(seconds)) if !text.trim().is_empty() => {
            Ok(hours * 3600 + minutes * 60 + seconds)
        }
        _ => Err(laravel::Error::msg(format!("Could not parse '{text}': invalid time"))),
    }
}

/// `processSlots`: the slots that end after they start (or cross into another day) and overlap
/// none kept before them.
fn process_slots(slots: &PhpArray) -> laravel::Result<PhpArray> {
    let mut kept: Vec<(i64, i64)> = Vec::new();
    let mut valid = Vec::new();

    for (_, interval) in slots {
        let from = seconds_of(&interval["from"])?;
        let to = seconds_of(&interval["to"])?;

        let crosses_days = isset(interval, "from_day")
            && isset(interval, "to_day")
            && display(&interval["from_day"]) != display(&interval["to_day"]);

        if from > to && !crosses_days {
            continue;
        }

        let overlaps = kept.iter().any(|(kept_from, kept_to)| {
            (*kept_from <= from && *kept_to >= from) || (*kept_from <= to && *kept_to >= to)
        });

        if !overlaps {
            kept.push((from, to));
            valid.push((
                Key::Int(i64::try_from(valid.len()).unwrap_or_default()),
                interval.clone(),
            ));
        }
    }

    Ok(valid)
}

/// `skipOverLappingSlots`: a day's slots (or each day's, keyed by day) without those that overlap.
fn skip_overlapping_slots(slots: &Value) -> laravel::Result<Value> {
    let mut filtered: PhpArray = Vec::new();

    for (key, slot) in entries(slots) {
        let is_day = slot
            .get(0)
            .or_else(|| slot.get("0"))
            .is_some_and(|first| first.is_array() || first.is_object());

        if is_day {
            set(&mut filtered, key, to_json(process_slots(&entries(&slot))?));
        } else {
            filtered = array_merge(filtered, process_slots(&vec![(Key::Int(0), slot)])?);
        }
    }

    Ok(to_json(filtered))
}

/// `validateSlots`: the slots without overlaps, day by day when they differ by day.
fn validate_slots(data: &Value) -> laravel::Result<Value> {
    if !isset(data, "same_slot_all_days") {
        return Ok(data["slots"].clone());
    }

    if is_truthy(&data["same_slot_all_days"]) {
        return skip_overlapping_slots(&data["slots"]);
    }

    let mut days = entries(&data["slots"]);
    for (_, slots) in &mut days {
        *slots = skip_overlapping_slots(slots)?;
    }

    Ok(to_json(days))
}

/// `formatSlots`: when the slots differ by day, every day of the week with its slots numbered
/// `{day}_slot_{n}`.
fn format_slots(data: &Value) -> Value {
    if !isset(data, "same_slot_all_days") || is_truthy(&data["same_slot_all_days"]) {
        return data["slots"].clone();
    }

    let mut days = entries(&data["slots"]);

    for day in 0..7 {
        let key = Key::Int(day);

        let slots = match days.iter().find(|(existing, _)| *existing == key) {
            None => json!([]),
            Some((_, slots)) => Value::Array(
                entries(slots)
                    .into_iter()
                    .enumerate()
                    .map(|(count, (_, slot))| {
                        let mut slot = match slot {
                            Value::Object(slot) => slot,
                            _ => Map::new(),
                        };
                        slot.insert("id".to_owned(), json!(format!("{day}_slot_{count}")));
                        Value::Object(slot)
                    })
                    .collect(),
            ),
        };

        set(&mut days, key, slots);
    }

    days.sort_by(|(first, _), (second, _)| match (first, second) {
        (Key::Int(first), Key::Int(second)) => first.cmp(second),
        (Key::Int(_), Key::Str(_)) => std::cmp::Ordering::Less,
        (Key::Str(_), Key::Int(_)) => std::cmp::Ordering::Greater,
        (Key::Str(first), Key::Str(second)) => first.cmp(second),
    });

    to_json(days)
}

/// `addSlots`: the empty slots of a type saved without any.
fn add_slots(data: &Value) -> Value {
    let by_day = json!([[], [], [], [], [], [], []]);

    if isset(data, "same_slot_all_days") && !is_truthy(&data["same_slot_all_days"]) {
        return by_day;
    }

    if display(&data["type"]) == "default" && display(&data["booking_type"]) == "many" {
        by_day
    } else {
        json!([])
    }
}

/// `$model->fill($data)` over `fillable`, as the values a row is written with.
fn fillable(data: &Value, fillable: &[&str]) -> Values {
    fill::fillable(data, fillable)
}

/// `BookingProductEventTicketRepository::sanitizeInput`.
fn sanitize(inputs: &mut Map<String, Value>, field: &str) {
    let value = inputs.get(field).cloned().unwrap_or(Value::Null);

    if value.is_null() || is_empty(&value) || value == json!("0.0000") || value == json!("0000-00-00 00:00:00") {
        inputs.insert(field.to_owned(), Value::Null);
    }
}

/// `BookingProductEventTicketRepository::saveEventTickets`: new tickets (`ticket_*`) created,
/// posted ones updated, the others deleted.
async fn save_event_tickets(data: &Value, booking_product_id: u64) -> laravel::Result<()> {
    let mut previous_ids: Vec<u64> = db::table("booking_product_event_tickets")
        .filter(col("booking_product_id").eq(booking_product_id))
        .pluck("id")
        .await?;

    let locale_codes: Vec<String> = locales::all().await?.into_iter().map(|locale| locale.code).collect();
    let current_locale = translator::locale();

    if !is_empty(&data["tickets"]) {
        for (ticket_id, inputs) in entries(&data["tickets"]) {
            let mut inputs = match inputs {
                Value::Object(inputs) => inputs,
                _ => Map::new(),
            };

            for field in ["special_price", "special_price_from", "special_price_to"] {
                sanitize(&mut inputs, field);
            }

            let ticket_key = ticket_id.to_string();

            let id = if ticket_key.contains("ticket_") {
                inputs.insert("booking_product_id".to_owned(), json!(booking_product_id));

                let id = db::table("booking_product_event_tickets")
                    .insert_get_id(fillable(&Value::Object(inputs.clone()), &TICKET_FILLABLE), "id")
                    .await?;

                u64::try_from(id).unwrap_or_default()
            } else {
                let id = ticket_key.parse::<u64>().unwrap_or_default();

                previous_ids.retain(|previous| *previous != id);

                let exists = db::table("booking_product_event_tickets")
                    .filter(col("id").eq(id))
                    .exists()
                    .await?;
                if !exists {
                    return Err(laravel::abort(404));
                }

                if fill::fills_any(&Value::Object(inputs.clone()), &TICKET_FILLABLE) {
                    db::table("booking_product_event_tickets")
                        .filter(col("id").eq(id))
                        .update(fillable(&Value::Object(inputs.clone()), &TICKET_FILLABLE))
                        .await?;
                }

                id
            };

            let translations = fill::translations(
                &Value::Object(inputs),
                &["name", "description"],
                &locale_codes,
                &current_locale,
            );
            fill::save_untimed_translations(
                "booking_product_event_ticket_translations",
                "booking_product_event_ticket_id",
                id,
                &translations,
            )
            .await?;
        }
    }

    if !previous_ids.is_empty() {
        db::table("booking_product_event_tickets")
            .filter(col("id").is_in(previous_ids.as_slice()))
            .delete()
            .await?;
    }

    Ok(())
}

/// `$typeRepositories[$type]->create($data)` or `->update($data, $id)` of a slot row.
async fn save_slot(
    booking_type: &str,
    data: &Value,
    booking_product_id: u64,
    existing: Option<u64>,
) -> laravel::Result<()> {
    let Some((table, slot_fillable)) = slot_table(booking_type) else {
        return Err(laravel::Error::msg(format!("Undefined array key \"{booking_type}\"")));
    };

    match existing {
        Some(id) => {
            if fill::fills_any(data, slot_fillable) {
                db::table(table)
                    .filter(col("id").eq(id))
                    .update(fillable(data, slot_fillable))
                    .await?;
            }
        }
        None => {
            let mut data = data.clone();
            data["booking_product_id"] = json!(booking_product_id);

            db::table(table).insert(vec![fillable(&data, slot_fillable)]).await?;
        }
    }

    Ok(())
}

/// `BookingProductRepository::create($data)`.
pub(crate) async fn create(mut data: Value) -> laravel::Result<()> {
    if isset(&data, "slots") && is_empty(&data["allow_slot_overlap"]) {
        data["slots"] = validate_slots(&data)?;
    }

    let id = db::table("booking_products")
        .insert_get_id(
            fillable(&data, &BOOKING_FILLABLE)
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u64::try_from(id).unwrap_or_default();

    let booking_type = display(&data["type"]);

    if booking_type == "event" {
        save_event_tickets(&data, id).await
    } else {
        save_slot(&booking_type, &data, id, None).await
    }
}

/// `BookingProductRepository::update($data, $id)`.
pub(crate) async fn update(mut data: Value, id: u64) -> laravel::Result<()> {
    let allow_overlap = !is_empty(&data["allow_slot_overlap"]);

    if isset(&data, "slots") && !allow_overlap {
        data["slots"] = skip_overlapping_slots(&data["slots"])?;
    }

    if fill::fills_any(&data, &BOOKING_FILLABLE) {
        db::table("booking_products")
            .filter(col("id").eq(id))
            .update(fillable(&data, &BOOKING_FILLABLE).set("updated_at", laravel::now()))
            .await?;
    }

    let booking_type = display(&data["type"]);

    for other in BOOKING_TYPES.iter().filter(|other| **other != booking_type) {
        let table = match slot_table(other) {
            Some((table, _)) => table,
            None => "booking_product_event_tickets",
        };

        db::table(table)
            .filter(col("booking_product_id").eq(id))
            .delete()
            .await?;
    }

    let saved_type: String = db::table("booking_products")
        .filter(col("id").eq(id))
        .value::<String>("type")
        .await?
        .unwrap_or_default();

    if saved_type == "event" {
        return save_event_tickets(&data, id).await;
    }

    let existing = match slot_table(&booking_type) {
        Some((table, _)) => {
            db::table(table)
                .filter(col("booking_product_id").eq(id))
                .value::<u64>("id")
                .await?
        }
        None => None,
    };

    if isset(&data, "slots") {
        data["slots"] = format_slots(&data);

        if !allow_overlap {
            data["slots"] = validate_slots(&data)?;
        }
    } else {
        data["slots"] = add_slots(&data);
    }

    save_slot(&booking_type, &data, id, existing).await
}

/// `Booking::update`'s booking settings: dates without a time padded to the day's bounds, then the
/// product's booking product updated, or created when it has none.
pub async fn save(data: &Value, product_id: u32) -> laravel::Result<()> {
    let Some(mut booking) = data.get("booking").filter(|booking| booking.is_object()).cloned() else {
        return Err(laravel::Error::msg("Undefined array key \"booking\""));
    };

    if isset(&booking, "type") && display(&booking["type"]) != "event" {
        for (key, time) in [("available_from", "00:00:00"), ("available_to", "23:59:59")] {
            let date = display(&booking[key]);

            if !is_empty(&booking[key]) && date.chars().count() <= 10 {
                booking[key] = json!(format!("{date} {time}"));
            }
        }
    }

    let existing: Option<u64> = db::table("booking_products")
        .filter(col("product_id").eq(product_id))
        .value("id")
        .await?;

    match existing {
        Some(id) => update(booking, id).await,
        None => {
            booking["product_id"] = json!(product_id);
            create(booking).await
        }
    }
}
