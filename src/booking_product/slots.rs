//! Port of the slot computations of `Webkul\BookingProduct\Helpers\Booking` and its type helpers
//! (`DefaultSlot`, `AppointmentSlot`, `TableSlot`, `RentalSlot`, `EventTicket`).

use std::collections::BTreeMap;

use laravel::time::{ToSpan, ZonedDateTime};
use serde_json::{Map, Value, json};

use super::{TypeSlot, add_minutes, entries, far_future, int, is_empty, item, local, minutes_of, parse_day, timestamp};
use crate::models::booking_product::BookingProduct;
use crate::support::php;
use crate::support::translator::trans;

/// `Booking::$daysOfWeek`.
pub const DAYS_OF_WEEK: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// `$requestedDate->format('w')`.
fn weekday(time: &ZonedDateTime) -> usize {
    usize::try_from(time.weekday().to_sunday_zero_offset()).unwrap_or(0)
}

/// The time windows of the requested day: every day's when the same slots apply all days, else
/// the weekday's (`$slot->slots[$requestedDate->format('w')] ?? []`).
fn time_durations(slot: &TypeSlot, requested_date: &ZonedDateTime) -> Value {
    if slot.same_slot_all_days() {
        slot.slots().clone()
    } else {
        item(slot.slots(), weekday(requested_date))
            .cloned()
            .unwrap_or(Value::Array(Vec::new()))
    }
}

/// Port of `$this->bookingHelpers[$type]->getSlotsByDate($bookingProduct, $date)`: the slots the
/// booking product offers on the `Y-m-d` date.
pub async fn get_slots_by_date(booking_product: &BookingProduct, date: &str) -> laravel::Result<Value> {
    let Some(slot) = TypeSlot::of(booking_product).await? else {
        return Ok(Value::Array(Vec::new()));
    };

    if is_empty(slot.slots()) {
        return Ok(Value::Array(Vec::new()));
    }

    let requested_date = parse_day(date)?;

    match &slot {
        TypeSlot::Default(default_slot) => {
            // `DefaultSlot::getSlotsByDate`.
            let (available_from, available_to) = availability_window(booking_product)?;

            if requested_date < available_from || requested_date > available_to {
                return Ok(Value::Array(Vec::new()));
            }

            if default_slot.booking_type == "one" {
                one_booking_for_many_days_slots(&slot, &requested_date)
            } else {
                slots_calculation(booking_product, &requested_date, &slot)
            }
        }
        _ => slots_calculation(booking_product, &requested_date, &slot),
    }
}

/// The booking product's availability: its own dates unless it is available every week, else from
/// today on (`getSlotDetails`).
fn availability_window(booking_product: &BookingProduct) -> laravel::Result<(ZonedDateTime, ZonedDateTime)> {
    let every_week = booking_product.available_every_week.unwrap_or(false);

    let available_from = match booking_product.available_from.filter(|_| !every_week) {
        Some(from) => local(from)?.start_of_day()?,
        None => php::now().start_of_day()?,
    };

    let available_to = match booking_product.available_to.filter(|_| !every_week) {
        Some(to) => local(to)?.end_of_day()?,
        None => far_future()?,
    };

    Ok((available_from, available_to))
}

/// Port of `DefaultSlot::getOneBookingForManyDaysSlots`: the bookings starting on the requested
/// weekday, each spanning to its end weekday.
fn one_booking_for_many_days_slots(slot: &TypeSlot, requested_date: &ZonedDateTime) -> laravel::Result<Value> {
    let mut slots = Vec::new();
    let now = php::now();

    for (_, time_duration) in entries(slot.slots()) {
        let from_day_index = int(&time_duration["from_day"]);
        let to_day_index = int(&time_duration["to_day"]);
        let current_day = i64::try_from(weekday(requested_date)).unwrap_or(0);

        if current_day != from_day_index {
            continue;
        }

        let end_day_diff = if from_day_index <= to_day_index {
            to_day_index - from_day_index
        } else {
            7 - from_day_index + to_day_index
        };

        let end_date = requested_date.checked_add(end_day_diff.days())?;

        let start_date = add_minutes(
            &requested_date.start_of_day()?,
            minutes_of(&display(&time_duration["from"])),
        )?;
        let end_date = add_minutes(&end_date.start_of_day()?, minutes_of(&display(&time_duration["to"])))?;

        if start_date <= now {
            continue;
        }

        slots.push(json!({
            "from": php::date("D, d M h:i A", &start_date),
            "to": php::date("D, d M h:i A", &end_date),
            "timestamp": format!("{}-{}", timestamp(&start_date), timestamp(&end_date)),
        }));
    }

    Ok(Value::Array(slots))
}

fn display(value: &Value) -> String {
    crate::support::core::config::display(value)
}

/// Port of `Booking::slotsCalculation`: the slots of the requested day, each time window cut into
/// slots of the slot's duration and break (an hour each for rentals, grouped by window), from now
/// on and within the booking's availability.
pub fn slots_calculation(
    booking_product: &BookingProduct,
    requested_date: &ZonedDateTime,
    slot: &TypeSlot,
) -> laravel::Result<Value> {
    let now = php::now();
    let is_rental = booking_product.r#type == "rental";

    let (available_to, time_durations) = if booking_product.r#type == "default" {
        // `getDefaultSlotDetails`: default slots have no dates of their own.
        let available_to = far_future()?;
        let time_durations = time_durations(slot, requested_date);

        if entries(&time_durations).is_empty() {
            return Ok(Value::Array(Vec::new()));
        }

        if item(&time_durations, 0).is_some_and(|first| first.get("status").is_some_and(|status| int(status) == 0)) {
            return closed_windows_slots(requested_date, slot, &time_durations, &now);
        }

        (available_to, time_durations)
    } else {
        let (available_from, available_to) = availability_window(booking_product)?;

        if *requested_date < available_from || *requested_date > available_to {
            return Ok(Value::Array(Vec::new()));
        }

        (available_to, time_durations(slot, requested_date))
    };

    let mut slots: Vec<Value> = Vec::new();
    let mut rental_slots: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    let mut rental_order: Vec<String> = Vec::new();

    let step = if is_rental { 60 } else { slot.duration() };

    for (index, time_duration) in entries(&time_durations) {
        let day_start = requested_date.start_of_day()?;

        let start_day_time = add_minutes(&day_start, minutes_of(&display(&time_duration["from"])))?;
        let end_day_time = add_minutes(&day_start, minutes_of(&display(&time_duration["to"])))?;

        let mut temp_start_day_time = start_day_time.clone();
        let mut is_first_iteration = true;

        loop {
            let mut from = temp_start_day_time.clone();

            temp_start_day_time = add_minutes(&temp_start_day_time, step)?;

            if !is_rental {
                if is_first_iteration {
                    is_first_iteration = false;
                } else {
                    from = add_minutes(&from, slot.break_time())?;
                    temp_start_day_time = add_minutes(&temp_start_day_time, slot.break_time())?;
                }
            }

            let to = temp_start_day_time.clone();

            // A window cut into empty slots never ends in PHP; it offers none here.
            if to <= from {
                break;
            }

            if !(start_day_time <= from
                && from <= available_to
                && available_to >= to
                && to >= start_day_time
                && from <= end_day_time
                && end_day_time >= to)
            {
                break;
            }

            let qty = time_duration
                .get("qty")
                .filter(|qty| !qty.is_null())
                .cloned()
                .unwrap_or(json!(1));

            if is_empty(&qty) || now > from {
                continue;
            }

            if is_rental {
                let group = rental_slots.entry(index.clone()).or_insert_with(|| {
                    rental_order.push(index.clone());

                    let mut group = Map::new();
                    group.insert(
                        "time".to_owned(),
                        json!(format!(
                            "{} - {}",
                            php::date("h:i A", &start_day_time),
                            php::date("h:i A", &end_day_time)
                        )),
                    );
                    group.insert("slots".to_owned(), Value::Array(Vec::new()));
                    group
                });

                if let Some(Value::Array(group_slots)) = group.get_mut("slots") {
                    group_slots.push(json!({
                        "from": php::date("h:i A", &from),
                        "to": php::date("h:i A", &to),
                        "from_timestamp": timestamp(&from),
                        "to_timestamp": timestamp(&to),
                        "qty": qty,
                    }));
                }
            } else {
                let stamp = format!("{}-{}", timestamp(&from), timestamp(&to));

                if !slots.iter().any(|slot| slot["timestamp"] == json!(stamp)) {
                    slots.push(json!({
                        "from": php::date("h:i A", &from),
                        "to": php::date("h:i A", &to),
                        "timestamp": stamp,
                        "qty": qty,
                    }));
                }
            }
        }
    }

    if is_rental {
        return Ok(php_array(
            rental_order
                .into_iter()
                .filter_map(|index| rental_slots.remove(&index).map(|group| (index, Value::Object(group))))
                .collect(),
        ));
    }

    // `usort` by `strtotime($slot['from'])`: the time of day.
    slots.sort_by_key(|slot| clock_minutes(slot["from"].as_str().unwrap_or_default()));

    Ok(Value::Array(slots))
}

/// The day of a default booking whose first window is closed: cut into slots of the slot's
/// duration and break from midnight to midnight, leaving out those overlapping a closed window.
fn closed_windows_slots(
    requested_date: &ZonedDateTime,
    slot: &TypeSlot,
    time_durations: &Value,
    now: &ZonedDateTime,
) -> laravel::Result<Value> {
    let start = requested_date.start_of_day()?;
    let end = requested_date.end_of_day()?;

    let mut slots = Vec::new();
    let mut current_time = start.clone();

    let step = slot.duration() + slot.break_time();

    if step <= 0 {
        // PHP never leaves the loop; there are no slots to cut.
        return Ok(Value::Array(slots));
    }

    while current_time < end {
        let to = add_minutes(&current_time, slot.duration())?;

        let mut is_closed = false;

        for (_, window) in entries(time_durations) {
            let open = window.get("status").filter(|status| !status.is_null()).map_or(1, int);

            if open == 0 {
                let closed_from = add_minutes(&start, minutes_of(&display(&window["from"])))?;
                let closed_to = add_minutes(&start, minutes_of(&display(&window["to"])))?;

                if current_time < closed_to && to > closed_from {
                    is_closed = true;

                    break;
                }
            }
        }

        if !is_closed && *now <= current_time {
            slots.push(json!({
                "from": php::date("h:i A", &current_time),
                "to": php::date("h:i A", &to),
                "timestamp": format!("{}-{}", timestamp(&current_time), timestamp(&to)),
                "qty": 1,
            }));
        }

        current_time = add_minutes(&current_time, step)?;
    }

    Ok(Value::Array(slots))
}

/// The minutes after midnight of an `h:i A` time, as `strtotime` orders them.
fn clock_minutes(time: &str) -> i64 {
    let (clock, meridiem) = time.split_once(' ').unwrap_or((time, ""));
    let minutes = minutes_of(clock);
    let hours = minutes / 60 % 12;

    let hours = if meridiem.eq_ignore_ascii_case("pm") {
        hours + 12
    } else {
        hours
    };

    hours * 60 + minutes % 60
}

/// A PHP array keyed by the given keys as `json_encode` writes it: a list when they run from 0,
/// else an object.
fn php_array(items: Vec<(String, Value)>) -> Value {
    let is_list = items
        .iter()
        .enumerate()
        .all(|(position, (key, _))| key == &position.to_string());

    if is_list {
        Value::Array(items.into_iter().map(|(_, value)| value).collect())
    } else {
        Value::Object(items.into_iter().collect())
    }
}

/// Port of `Booking::getWeekSlotDurations`: each weekday's time windows in 12-hour times, those
/// shorter than the slot's duration left out.
pub async fn get_week_slot_durations(booking_product: &BookingProduct) -> laravel::Result<Vec<Value>> {
    let Some(slot) = TypeSlot::of(booking_product).await? else {
        return Ok(Vec::new());
    };

    // `$bookingProduct->appointment_slot ?? $bookingProduct->table_slot`.
    let min_duration = match &slot {
        TypeSlot::Appointment(_) | TypeSlot::Table(_) => slot.duration(),
        _ => 0,
    };

    let mut slots_by_days = Vec::new();

    for (index, day) in DAYS_OF_WEEK.iter().enumerate() {
        let slots = if slot.same_slot_all_days() {
            slot.slots().clone()
        } else {
            item(slot.slots(), index).cloned().unwrap_or(Value::Null)
        };

        let converted: Vec<Value> = entries(&slots)
            .into_iter()
            .map(|(_, slot)| {
                json!({
                    "from": twelve_hours(&display(&slot["from"])),
                    "to": twelve_hours(&display(&slot["to"])),
                })
            })
            .filter(|slot| {
                let from = slot["from"].as_str().unwrap_or_default();
                let to = slot["to"].as_str().unwrap_or_default();

                !from.is_empty()
                    && !to.is_empty()
                    && (clock_minutes(to) - clock_minutes(from)) * 60 >= min_duration * 60
            })
            .collect();

        slots_by_days.push(json!({
            "name": trans(day, &[]),
            "slots": converted,
        }));
    }

    Ok(slots_by_days)
}

/// `Carbon::createFromTimeString($time)->format('h:i a')`.
fn twelve_hours(time: &str) -> String {
    let minutes = minutes_of(time);
    let hours = minutes / 60 % 24;

    format!(
        "{:02}:{:02} {}",
        (hours + 11) % 12 + 1,
        minutes % 60,
        if hours < 12 { "am" } else { "pm" }
    )
}

/// Port of `Booking::getTodaySlotsHtml`: today's windows, or a closed notice.
pub async fn get_today_slots_html(booking_product: &BookingProduct) -> laravel::Result<String> {
    let week_slots = get_week_slot_durations(booking_product).await?;
    let today = weekday(&php::now());

    let slots: Vec<String> = week_slots
        .get(today)
        .and_then(|day| day["slots"].as_array())
        .map(|slots| {
            slots
                .iter()
                .map(|slot| format!("{} - {}", display(&slot["from"]), display(&slot["to"])))
                .collect()
        })
        .unwrap_or_default();

    Ok(if slots.is_empty() {
        format!(
            "<span class=\"text-danger\">{}</span>",
            trans("shop::app.products.booking.closed", &[])
        )
    } else {
        slots.join(" | ")
    })
}

/// Port of `Booking::getCalendarAvailability`: what the storefront date picker allows.
pub async fn get_calendar_availability(booking_product: &BookingProduct) -> laravel::Result<Value> {
    let force_date_range = matches!(booking_product.r#type.as_str(), "default" | "event");
    let slot = TypeSlot::of(booking_product).await?;

    let date = |timestamp: Option<laravel::time::Timestamp>| -> laravel::Result<Value> {
        Ok(match timestamp {
            Some(timestamp) => json!(php::date("Y-m-d", &local(timestamp)?)),
            None => Value::Null,
        })
    };

    let prevent_scheduling_before = match &slot {
        Some(TypeSlot::Table(table)) => table.prevent_scheduling_before,
        _ => 0,
    };

    Ok(json!({
        "valid_weekdays": valid_weekdays(booking_product, slot.as_ref()),
        "available_every_week": !force_date_range && booking_product.available_every_week.unwrap_or(false),
        "available_from": date(booking_product.available_from)?,
        "available_to": date(booking_product.available_to)?,
        "prevent_scheduling_before": prevent_scheduling_before,
        "disabled_dates": disabled_dates(booking_product, slot.as_ref()).await?,
    }))
}

/// `getDisabledDates`: today, when none of its slots is left.
async fn disabled_dates(booking_product: &BookingProduct, slot: Option<&TypeSlot>) -> laravel::Result<Vec<String>> {
    if !matches!(
        booking_product.r#type.as_str(),
        "default" | "appointment" | "table" | "rental"
    ) {
        return Ok(Vec::new());
    }

    let renting_type = match slot {
        Some(TypeSlot::Rental(rental)) => rental.renting_type.as_str(),
        _ => "daily",
    };

    if booking_product.r#type == "rental" && renting_type == "daily" {
        return Ok(Vec::new());
    }

    let today = php::date("Y-m-d", &php::now());
    let slots = get_slots_by_date(booking_product, &today).await?;

    Ok(if is_empty(&slots) { vec![today] } else { Vec::new() })
}

/// `getValidWeekdays`: the weekdays (0 for Sunday) with bookable slots.
fn valid_weekdays(booking_product: &BookingProduct, slot: Option<&TypeSlot>) -> Vec<i64> {
    let all_days: Vec<i64> = (0..7).collect();

    let Some(slot) = slot else {
        return all_days;
    };

    if let TypeSlot::Default(default_slot) = slot
        && default_slot.booking_type == "one"
    {
        let mut weekdays = Vec::new();

        for (_, entry) in entries(slot.slots()) {
            let day = int(&entry["from_day"]);

            if !weekdays.contains(&day) {
                weekdays.push(day);
            }
        }

        return weekdays;
    }

    let renting_type = match slot {
        TypeSlot::Rental(rental) => Some(rental.renting_type.as_str()),
        _ => None,
    };

    if booking_product.r#type == "rental" && renting_type == Some("daily") {
        return all_days;
    }

    let is_rental_hourly =
        booking_product.r#type == "rental" && matches!(renting_type, Some("hourly" | "daily_hourly"));

    if slot.same_slot_all_days() && !is_empty(slot.slots()) {
        return if !is_rental_hourly || has_usable_rental_slot_entry(slot.slots()) {
            all_days
        } else {
            Vec::new()
        };
    }

    all_days
        .into_iter()
        .filter(|day| {
            let Some(day_slots) = usize::try_from(*day).ok().and_then(|day| item(slot.slots(), day)) else {
                return false;
            };

            !is_empty(day_slots) && (!is_rental_hourly || has_usable_rental_slot_entry(day_slots))
        })
        .collect()
}

/// `hasUsableRentalSlotEntry`: whether a window is at least an hour wide.
fn has_usable_rental_slot_entry(entries_of_day: &Value) -> bool {
    entries(entries_of_day).into_iter().any(|(_, entry)| {
        let (Some(from), Some(to)) = (entry.get("from"), entry.get("to")) else {
            return false;
        };

        if from.is_null() || to.is_null() {
            return false;
        }

        minutes_of(&display(to)) - minutes_of(&display(from)) >= 60
    })
}

/// `Booking::getSlotsByDate` for today's date of a cart item: whether the item's slot is still
/// offered on its date (`isSlotExpired`).
pub async fn is_slot_expired(booking_product: &BookingProduct, booking: &Value) -> laravel::Result<bool> {
    let date = display(&booking["date"]);
    let slots = get_slots_by_date(booking_product, &date).await?;
    let requested = display(&booking["slot"]);

    let exists = entries(&slots)
        .into_iter()
        .any(|(_, slot)| display(&slot["timestamp"]) == requested);

    Ok(!exists)
}

/// `Carbon::now()->startOfDay()` and kin for the rental's daily dates.
pub fn day_bounds(date: &str, end_of_day: bool) -> laravel::Result<ZonedDateTime> {
    let start = parse_day(date)?;

    if end_of_day {
        // `Carbon::createFromTimeString($date.' 24:00:00')`: the next midnight.
        Ok(start.checked_add(1.day())?)
    } else {
        Ok(start)
    }
}
