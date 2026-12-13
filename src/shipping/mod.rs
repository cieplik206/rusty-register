//! Bagisto's `Webkul\Shipping` package: the `Shipping` facade
//! (`packages/Webkul/Shipping/src/Shipping.php`) and its carriers.

pub mod carriers;
pub mod registry;

use laravel::model::create;
use serde_json::Value;

use self::carriers::{Carrier, FlatRate, Free};
use crate::checkout::cart::Cart;
use crate::checkout::decimal;
use crate::models::checkout::{Cart as CartModel, CartShippingRate};
use crate::support::core;

/// The rates one carrier offers, as `collectRates()` groups them.
#[derive(Clone, Debug)]
pub struct CarrierRates {
    pub carrier_title: String,
    pub rates: Vec<CartShippingRate>,
}

/// What `collectRates()` answers: the rates of each active carrier, keyed by carrier code in the
/// order the carriers are configured.
#[derive(Clone, Debug)]
pub struct CollectedRates {
    pub shipping_methods: Vec<(String, CarrierRates)>,
}

/// An active shipping method, as `getShippingMethods()` lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShippingMethod {
    pub code: String,
    pub method: String,
    pub method_title: String,
    pub description: Option<String>,
}

/// Port of `Webkul\Shipping\Shipping::collectRates`: the rates of every active carrier for the
/// cart, stored against it; `None` without a cart.
pub async fn collect_rates(cart: &Cart) -> laravel::Result<Option<CollectedRates>> {
    let Some(model) = cart.get_cart().await? else {
        return Ok(None);
    };

    let rates = calculate_rates(cart).await?;
    replace_rates(cart, &model, rates).await.map(Some)
}

pub(crate) async fn replace_rates(
    cart: &Cart,
    model: &CartModel,
    rates: Vec<CartShippingRate>,
) -> laravel::Result<CollectedRates> {
    remove_all_shipping_rates(cart).await?;
    let rates = save_all_shipping_rates(cart, model, rates).await?;

    Ok(CollectedRates {
        shipping_methods: grouped_all_shipping_rates(rates),
    })
}

/// Quote the configured carriers for the current cart without changing any stored shipping rate.
pub async fn calculate_rates(cart: &Cart) -> laravel::Result<Vec<CartShippingRate>> {
    let Some(model) = cart.get_cart().await? else {
        return Ok(Vec::new());
    };
    let digits = core::load()
        .await?
        .base_currency()
        .map_or(2, |currency| currency.decimal);
    let goods = crate::checkout::quote::goods_after_discount(&model.items().get().await?, digits);
    rates_for(cart, &goods).await
}

pub(crate) async fn rates_for(
    cart: &Cart,
    goods: &laravel::numeric::Decimal,
) -> laravel::Result<Vec<CartShippingRate>> {
    let mut rates = Vec::new();

    let extensions: Vec<_> = registry::all()
        .into_iter()
        .filter(|c| registry::allowed(c.code()))
        .collect();
    for code in carrier_codes().into_iter().filter(|code| registry::allowed(code)) {
        if extensions.iter().any(|entry| entry.code() == code) {
            continue;
        }
        let rate = match code.as_str() {
            "flatrate" => FlatRate.calculate(cart).await?,
            "free" => Free.calculate(cart).await?,
            _ => None,
        };

        rates.extend(rate);
    }

    for carrier in extensions {
        if carrier.listing().await?.is_some() {
            rates.extend(carrier.calculate_for(cart, goods).await?);
        }
    }

    for rate in &mut rates {
        let valid = |amount: f64| amount.is_finite() && amount >= 0.0;
        let price = rate
            .price
            .filter(|p| valid(*p))
            .ok_or_else(|| laravel::Error::msg("Missing shipping price"))?;
        let base = rate
            .base_price
            .filter(|p| valid(*p))
            .ok_or_else(|| laravel::Error::msg("Missing base shipping price"))?;
        rate.price_incl_tax = decimal(price).round(4);
        rate.base_price_incl_tax = decimal(base).round(4);
    }
    Ok(rates)
}

/// Port of `Webkul\Shipping\Shipping::removeAllShippingRates`: delete the rates collected for
/// the cart.
pub async fn remove_all_shipping_rates(cart: &Cart) -> laravel::Result<()> {
    let Some(model) = cart.get_cart().await? else {
        return Ok(());
    };

    CartShippingRate::query()
        .filter(CartShippingRate::cart_id.eq(model.id))
        .delete()
        .await?;

    Ok(())
}

/// Port of `Webkul\Shipping\Shipping::saveAllShippingRates`: store the rates against the cart and
/// its shipping address; nothing is stored for a cart without one. An unsaved address set on the
/// cart, as a shipping estimate sets one, leaves the rates without an address id.
async fn save_all_shipping_rates(
    facade: &Cart,
    cart: &CartModel,
    rates: Vec<CartShippingRate>,
) -> laravel::Result<Vec<CartShippingRate>> {
    let cart_address_id = match facade.unsaved_address() {
        Some(_) => None,
        None => match cart.shipping_address().first().await? {
            Some(shipping_address) => Some(shipping_address.id),
            None => return Ok(rates),
        },
    };

    let mut saved = Vec::with_capacity(rates.len());

    for rate in rates {
        let price = rate.price.unwrap_or_default();
        let base_price = rate.base_price.unwrap_or_default();

        saved.push(
            create!(CartShippingRate {
                carrier: rate.carrier,
                carrier_title: rate.carrier_title,
                method: rate.method,
                method_title: rate.method_title,
                method_description: rate.method_description,
                price: price,
                base_price: base_price,
                price_incl_tax: rate.price_incl_tax,
                base_price_incl_tax: rate.base_price_incl_tax,
                applied_tax_rate: rate.applied_tax_rate,
                tax_percent: rate.tax_percent,
                tax_amount: rate.tax_amount,
                base_tax_amount: rate.base_tax_amount,
                discount_amount: rate.discount_amount,
                base_discount_amount: rate.base_discount_amount,
                cart_id: cart.id,
                cart_address_id: cart_address_id,
            })
            .await?,
        );
    }

    Ok(saved)
}

/// Port of `Webkul\Shipping\Shipping::getGroupedAllShippingRates`: the rates grouped by carrier.
pub(crate) fn grouped_all_shipping_rates(rates: Vec<CartShippingRate>) -> Vec<(String, CarrierRates)> {
    let mut grouped: Vec<(String, CarrierRates)> = Vec::new();

    for rate in rates {
        match grouped.iter_mut().find(|(carrier, _)| *carrier == rate.carrier) {
            Some((_, carrier)) => carrier.rates.push(rate),
            None => grouped.push((
                rate.carrier.clone(),
                CarrierRates {
                    carrier_title: rate.carrier_title.clone(),
                    rates: vec![rate],
                },
            )),
        }
    }

    grouped
}

/// Port of `Webkul\Shipping\Shipping::isMethodCodeExists`: whether a collected rate has the method
/// code.
pub async fn is_method_code_exists(cart: &Cart, shipping_method_code: &str) -> laravel::Result<bool> {
    Ok(calculate_rates(cart)
        .await?
        .iter()
        .any(|rate| rate.method == shipping_method_code))
}

/// Port of `Webkul\Shipping\Shipping::getShippingMethods`: the active carriers' methods.
pub async fn get_shipping_methods() -> laravel::Result<Vec<ShippingMethod>> {
    let mut methods = Vec::new();

    let extensions: Vec<_> = registry::all()
        .into_iter()
        .filter(|c| registry::allowed(c.code()))
        .collect();
    for code in carrier_codes().into_iter().filter(|code| registry::allowed(code)) {
        if extensions.iter().any(|entry| entry.code() == code) {
            continue;
        }
        let carrier = Carrier::new(&code);

        if !carrier.is_available().await? {
            continue;
        }

        methods.push(ShippingMethod {
            method: carrier.method(),
            method_title: carrier.config_str("title").await?,
            description: Some(carrier.config_str("description").await?),
            code,
        });
    }

    for carrier in extensions {
        methods.extend(carrier.listing().await?);
    }

    Ok(methods)
}

/// The codes of the carriers `config('carriers')` declares, in order.
fn carrier_codes() -> Vec<String> {
    core::config::get("carriers")
        .and_then(Value::as_object)
        .map(|carriers| carriers.keys().cloned().collect())
        .unwrap_or_default()
}
