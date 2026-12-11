//! What each product type shows of its price: `getProductPrices`, `getPriceHtml` and
//! `haveDiscount` of `Webkul\Product\Type\AbstractType` and the types overriding them.

use crate::support::views::composed as view;
use laravel::numeric::Decimal;
use serde_json::{Value, json};

use super::data::ProductData;
use super::types;
use crate::booking_product::{booking_product_of, cart as booking_cart};
use crate::support::core;

/// The four indexed prices `AbstractType` reads (`getMinimalPrice`, `getRegularMinimalPrice`,
/// `getMaximumPrice`, `getRegularMaximumPrice`), each the `price` attribute without a price index
/// for the current channel and customer group.
#[derive(Clone, Copy, Debug)]
struct Indexed {
    min: f64,
    regular_min: f64,
    max: f64,
    regular_max: f64,
}

fn indexed(data: &ProductData, channel_id: u32, group_id: u32) -> Indexed {
    let price = data.price();

    match types::price_index(data, channel_id, group_id) {
        Some(index) => Indexed {
            min: decimal(&index.min_price),
            regular_min: decimal(&index.regular_min_price),
            max: decimal(&index.max_price),
            regular_max: decimal(&index.regular_max_price),
        },
        None => Indexed {
            min: price,
            regular_min: price,
            max: price,
            regular_max: price,
        },
    }
}

fn decimal(value: &Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

/// `['price' => core()->convertPrice($amount), 'formatted_price' => core()->currency($amount)]`.
async fn converted(amount: f64) -> laravel::Result<Value> {
    let core = core::load().await?;

    Ok(json!({
        "price": core.convert_price(amount, None).await?,
        "formatted_price": core.currency(amount).await?,
    }))
}

/// Port of `AbstractType::haveDiscount` (and `Booking::haveDiscount`): whether the indexed minimal
/// price differs from the regular one.
pub async fn have_discount(data: &ProductData) -> laravel::Result<bool> {
    let (channel_id, group_id) = types::current_pricing().await?;

    let discounted =
        types::price_index(data, channel_id, group_id).is_some_and(|index| index.min_price != index.regular_min_price);

    if data.product.r#type == "booking" && !discounted {
        return booking_cart::has_ticket_on_sale(data.product.id).await;
    }

    Ok(discounted)
}

/// Port of `getProductPrices()` of the product's type.
pub async fn product_prices(data: &ProductData) -> laravel::Result<Value> {
    let (channel_id, group_id) = types::current_pricing().await?;
    let prices = indexed(data, channel_id, group_id);

    match data.product.r#type.as_str() {
        // `Configurable::getProductPrices`: the prices as indexed, not converted.
        "configurable" => {
            let core = core::load().await?;

            Ok(json!({
                "regular": {
                    "price": prices.regular_min,
                    "formatted_price": core.currency(prices.regular_min).await?,
                },
                "final": {
                    "price": prices.min,
                    "formatted_price": core.currency(prices.min).await?,
                },
            }))
        }
        "bundle" => Ok(json!({
            "from": {
                "regular": converted(prices.regular_min).await?,
                "final": converted(prices.min).await?,
            },
            "to": {
                "regular": converted(prices.regular_max).await?,
                "final": converted(prices.max).await?,
            },
        })),
        _ => Ok(json!({
            "regular": converted(data.price()).await?,
            "final": converted(prices.min).await?,
        })),
    }
}

/// Port of `getPriceHtml()` of the product's type: its prices rendered by the type's price view.
pub async fn price_html(data: &ProductData) -> laravel::Result<String> {
    let template = match data.product.r#type.as_str() {
        "configurable" => "shop.products.prices.configurable",
        "bundle" => "shop.products.prices.bundle",
        "grouped" => "shop.products.prices.grouped",
        "booking" => {
            if let Some(html) = booking_price_html(data).await? {
                return Ok(html);
            }

            "shop.products.prices.index"
        }
        _ => "shop.products.prices.index",
    };

    let prices = product_prices(data).await?;

    let html = view(template, json!({ "prices": prices })).render()?;

    Ok(html.as_str().to_owned())
}

/// Port of `Booking::getPriceHtml`: "Starting from" the product's price with the cheapest ticket
/// or rental rate added, for events and rentals; `None` to fall back to the default price view.
async fn booking_price_html(data: &ProductData) -> laravel::Result<Option<String>> {
    let Some(booking_product) = booking_product_of(data.product.id).await? else {
        return Ok(None);
    };

    let Some((regular_extra, final_extra)) = booking_cart::cheapest_booking_extras(&booking_product).await? else {
        return Ok(None);
    };

    let (channel_id, group_id) = types::current_pricing().await?;
    let prices = indexed(data, channel_id, group_id);

    let regular_from = prices.regular_min + regular_extra;
    let final_from = prices.min + final_extra;

    let label_key = match booking_product.r#type.as_str() {
        "event" => "shop::app.products.view.type.booking.event.starting-from",
        "rental" => "shop::app.products.view.type.booking.rental.starting-from",
        _ => return Ok(None),
    };

    let html = view(
        "shop.products.prices.booking-starting-from",
        json!({
            "label": crate::support::translator::trans(label_key, &[]),
            "prices": {
                "regular": converted(regular_from).await?,
                "final": converted(final_from).await?,
            },
        }),
    )
    .render()?;

    Ok(Some(html.as_str().to_owned()))
}
