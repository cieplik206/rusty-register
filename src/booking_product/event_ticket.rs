//! Port of `packages/Webkul/BookingProduct/src/Helpers/EventTicket.php` (its ticket side; the
//! cart checks live in [`super::cart`]).

use serde_json::{Value, json};

use super::local;
use crate::models::booking_product::{BookingProduct, BookingProductEventTicket, BookingProductEventTicketTranslation};
use crate::shop::resources::translated;
use crate::support::core;
use crate::support::php;
use crate::support::translator::trans;

/// `$bookingProduct->event_tickets`.
pub async fn event_tickets(booking_product: &BookingProduct) -> laravel::Result<Vec<BookingProductEventTicket>> {
    BookingProductEventTicket::query()
        .filter(BookingProductEventTicket::booking_product_id.eq(booking_product.id))
        .order_by(BookingProductEventTicket::id)
        .get()
        .await
}

/// `$bookingProduct->event_tickets()->find($ticketId)`.
pub async fn find_ticket(
    booking_product: &BookingProduct,
    ticket_id: &Value,
) -> laravel::Result<Option<BookingProductEventTicket>> {
    let Ok(ticket_id) = crate::support::core::config::display(ticket_id).trim().parse::<u64>() else {
        return Ok(None);
    };

    BookingProductEventTicket::query()
        .filter(BookingProductEventTicket::booking_product_id.eq(booking_product.id))
        .filter(BookingProductEventTicket::id.eq(ticket_id))
        .first()
        .await
}

/// `$ticket->name` and `$ticket->description`: the current locale's translation, else the
/// fallback locale's.
pub async fn ticket_translation(
    ticket: &BookingProductEventTicket,
) -> laravel::Result<(Option<String>, Option<String>)> {
    let translations = BookingProductEventTicketTranslation::query()
        .filter(BookingProductEventTicketTranslation::booking_product_event_ticket_id.eq(ticket.id))
        .get()
        .await?;

    fn locale_of(translation: &BookingProductEventTicketTranslation) -> &str {
        translation.locale.as_str()
    }

    Ok((
        translated(&translations, locale_of, |translation| translation.name.clone()),
        translated(&translations, locale_of, |translation| translation.description.clone()),
    ))
}

/// `(float) $decimal`.
pub fn float(value: Option<&laravel::numeric::Decimal>) -> f64 {
    value.and_then(laravel::numeric::Decimal::to_f64).unwrap_or(0.0)
}

/// Port of `EventTicket::isInSale`: whether the ticket's special price applies now.
pub fn is_in_sale(ticket: &BookingProductEventTicket) -> bool {
    let now = laravel::now().timestamp();

    ticket.special_price.is_some()
        && float(ticket.special_price.as_ref()) > 0.0
        && ticket.special_price_from.is_none_or(|from| from <= now)
        && ticket.special_price_to.is_none_or(|to| to > now)
}

/// The price a ticket sells at: its special price while in sale, else its price.
pub fn ticket_price(ticket: &BookingProductEventTicket) -> f64 {
    if is_in_sale(ticket) {
        float(ticket.special_price.as_ref())
    } else {
        float(ticket.price.as_ref())
    }
}

/// Port of `EventTicket::getEventDate`: when the event runs.
pub fn get_event_date(booking_product: &BookingProduct) -> laravel::Result<String> {
    let format = |timestamp: Option<laravel::time::Timestamp>| -> laravel::Result<String> {
        Ok(match timestamp {
            Some(timestamp) => php::date("d F, Y h:i A", &local(timestamp)?),
            None => php::date("d F, Y h:i A", &php::now()),
        })
    };

    Ok(format!(
        "{} - {}",
        format(booking_product.available_from)?,
        format(booking_product.available_to)?
    ))
}

/// Port of `EventTicket::getTickets`: the event's tickets with their prices, each also added to
/// the product's own price (`base_price`, its final price).
pub async fn get_tickets(booking_product: &BookingProduct, base_price: f64) -> laravel::Result<Vec<Value>> {
    let tickets = event_tickets(booking_product).await?;

    if tickets.is_empty() {
        return Ok(Vec::new());
    }

    format_price(&tickets, base_price).await
}

/// Port of `EventTicket::formatPrice`.
pub async fn format_price(tickets: &[BookingProductEventTicket], base_price: f64) -> laravel::Result<Vec<Value>> {
    let core = core::load().await?;
    let mut formatted = Vec::new();

    for ticket in tickets {
        let (name, description) = ticket_translation(ticket).await?;

        let mut data = serde_json::to_value(ticket)?;
        data["name"] = json!(name);
        data["description"] = json!(description);

        let regular = float(ticket.price.as_ref());
        let price = ticket_price(ticket);

        if is_in_sale(ticket) {
            data["original_converted_price"] = json!(core.convert_price(regular, None).await?);
            data["original_formatted_price"] = json!(core.currency(regular).await?);
        }

        let formatted_price = core.currency(price).await?;

        data["id"] = json!(ticket.id);
        data["converted_price"] = json!(core.convert_price(price, None).await?);
        data["formatted_price"] = json!(formatted_price);
        data["formatted_price_text"] = json!(trans(
            "shop::app.products.booking.per-ticket-price",
            &[("price", &formatted_price)]
        ));

        let total_price = base_price + price;
        data["total_price"] = json!(core.convert_price(total_price, None).await?);
        data["formatted_total_price"] = json!(core.currency(total_price).await?);

        formatted.push(data);
    }

    Ok(formatted)
}

/// `Booking::getCheapestBookingExtras` for an event: the cheapest ticket, before and after its
/// special price; `None` without tickets.
pub async fn cheapest_ticket_extras(booking_product: &BookingProduct) -> laravel::Result<Option<(f64, f64)>> {
    let tickets = event_tickets(booking_product).await?;

    let regular = tickets
        .iter()
        .map(|ticket| float(ticket.price.as_ref()))
        .reduce(f64::min);
    let final_price = tickets.iter().map(ticket_price).reduce(f64::min);

    Ok(regular.zip(final_price))
}
