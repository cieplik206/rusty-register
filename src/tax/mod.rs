//! Bagisto's `Webkul\Tax` package: the `Tax` facade (`packages/Webkul/Tax/src/Tax.php`).

pub mod repositories;
use std::cmp::Ordering;

use serde_json::Value;

use crate::config::bagisto::Bagisto;
use crate::models::tax::{TaxCategory, TaxMap, TaxRate};
use crate::product::data::{is_empty, to_number};
use crate::support::core;
use crate::support::php;

/// `Tax::TAX_RATE_PRECISION`.
const TAX_RATE_PRECISION: i32 = 4;

/// `Tax::TAX_AMOUNT_PRECISION`.
const TAX_AMOUNT_PRECISION: i32 = 2;

/// An address a tax rate is matched against: `getDefaultAddress()`, `getShippingOriginAddress()`
/// and the cart addresses all carry these three fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaxAddress {
    pub country: Option<String>,
    pub state: Option<String>,
    pub postcode: Option<String>,
}

/// One tax rate's share of `getTaxBreakdown()`: its total and the items taxed at it.
#[derive(Clone, Debug, PartialEq)]
pub struct TaxBreakdown {
    pub tax_amount: f64,
    pub items: Vec<TaxBreakdownItem>,
}

/// An item of a [`TaxBreakdown`]: its name, its tax and the amount it was taxed on.
#[derive(Clone, Debug, PartialEq)]
pub struct TaxBreakdownItem {
    pub name: String,
    pub tax_amount: f64,
    pub taxable_amount: f64,
}

/// Port of `Webkul\Tax\Tax::isInclusiveTaxProductPrices`.
pub async fn is_inclusive_tax_product_prices() -> laravel::Result<bool> {
    Ok(core::load().await?.config_str("sales.taxes.calculation.product_prices") == "including_tax")
}

/// Port of `Webkul\Tax\Tax::isInclusiveTaxShippingPrices`.
pub async fn is_inclusive_tax_shipping_prices() -> laravel::Result<bool> {
    Ok(core::load()
        .await?
        .config_str("sales.taxes.calculation.shipping_prices")
        == "including_tax")
}

/// Whether a discount reduces the tax an including-tax price contains. Bagisto taxes the full price.
pub async fn is_included_tax_reduced_by_discount() -> laravel::Result<bool> {
    Ok(core::load()
        .await?
        .config_flag("sales.taxes.calculation.discount_reduces_included_tax"))
}

/// Port of `Webkul\Tax\Tax::getTaxRatesWithAmount`: the tax of a cart, order, invoice or refund
/// (its `items` and `selected_shipping_rate`) summed per rate, labelled `Name (percent%)`, in the
/// order the rates first appear.
pub async fn get_tax_rates_with_amount(that: &Value, as_base: bool) -> laravel::Result<Vec<(String, f64)>> {
    let mut taxes: Vec<(String, f64)> = Vec::new();

    let mut add = |label: String, amount: f64| match taxes.iter_mut().find(|(rate, _)| *rate == label) {
        Some((_, total)) => *total += amount,
        None => taxes.push((label, amount)),
    };

    for item in items_of(that) {
        add(rate_label(item), tax_amount_of(item, as_base));
    }

    if let Some(shipping) = selected_shipping_rate(that)
        && number(shipping, "tax_amount") > 0.0
    {
        add(rate_label(shipping), tax_amount_of(shipping, as_base));
    }

    Ok(taxes
        .into_iter()
        .map(|(rate, amount)| (rate, php::round(amount, TAX_AMOUNT_PRECISION)))
        .collect())
}

/// Port of `Webkul\Tax\Tax::getTaxBreakdown`: the tax of each rate with the items taxed at it.
pub async fn get_tax_breakdown(that: &Value, as_base: bool) -> laravel::Result<Vec<(String, TaxBreakdown)>> {
    let core = core::load().await?;
    let apply_tax_after_discount = core.config_str("sales.taxes.calculation.apply_tax_on") != "before_discount";
    let discount_reduces =
        |inclusive: bool, included: bool| if inclusive { included } else { apply_tax_after_discount };
    let included_reduced = is_included_tax_reduced_by_discount().await?;
    let is_inclusive_products = is_inclusive_tax_product_prices().await?;

    let mut breakdown: Vec<(String, TaxBreakdown)> = Vec::new();

    let mut add = |label: String, amount: f64, item: TaxBreakdownItem| {
        let index = match breakdown.iter().position(|(rate, _)| *rate == label) {
            Some(index) => index,
            None => {
                breakdown.push((
                    label,
                    TaxBreakdown {
                        tax_amount: 0.0,
                        items: Vec::new(),
                    },
                ));
                breakdown.len() - 1
            }
        };

        breakdown[index].1.tax_amount += amount;
        breakdown[index].1.items.push(item);
    };

    for item in items_of(that) {
        if item.get("tax_percent").is_none_or(is_empty) {
            continue;
        }

        let mut base = if as_base {
            number(item, "base_total")
        } else {
            number(item, "total")
        };

        if discount_reduces(is_inclusive_products, included_reduced) {
            base -= if as_base {
                number(item, "base_discount_amount")
            } else {
                number(item, "discount_amount")
            };
        }

        let amount = tax_amount_of(item, as_base);

        add(
            rate_label(item),
            amount,
            TaxBreakdownItem {
                name: core::config::display(&item["name"]),
                tax_amount: php::round(amount, TAX_AMOUNT_PRECISION),
                taxable_amount: php::round(base, TAX_AMOUNT_PRECISION),
            },
        );
    }

    if let Some(shipping) = selected_shipping_rate(that)
        && number(shipping, "tax_amount") > 0.0
    {
        let mut base = if as_base {
            number(shipping, "base_price")
        } else {
            number(shipping, "price")
        };

        if discount_reduces(is_inclusive_tax_shipping_prices().await?, included_reduced) {
            base -= if as_base {
                number(shipping, "base_discount_amount")
            } else {
                number(shipping, "discount_amount")
            };
        }

        let amount = tax_amount_of(shipping, as_base);

        add(
            rate_label(shipping),
            amount,
            TaxBreakdownItem {
                name: String::new(),
                tax_amount: php::round(amount, TAX_AMOUNT_PRECISION),
                taxable_amount: php::round(base, TAX_AMOUNT_PRECISION),
            },
        );
    }

    for (_, data) in &mut breakdown {
        data.tax_amount = php::round(data.tax_amount, TAX_AMOUNT_PRECISION);
    }

    Ok(breakdown)
}

/// Port of `Webkul\Tax\Tax::getShippingOriginAddress`: the address the store ships from.
pub async fn get_shipping_origin_address() -> laravel::Result<TaxAddress> {
    let core = core::load().await?;

    Ok(TaxAddress {
        country: Some(configured_country(core.config_str("sales.shipping.origin.country"))),
        state: nullable(core.config_data("sales.shipping.origin.state")),
        postcode: nullable(core.config_data("sales.shipping.origin.zipcode")),
    })
}

/// Port of `Webkul\Tax\Tax::getDefaultAddress`: the configured default destination, falling back
/// to the application's default country.
pub async fn get_default_address() -> laravel::Result<TaxAddress> {
    let core = core::load().await?;

    Ok(TaxAddress {
        country: Some(configured_country(
            core.config_str("sales.taxes.default_destination_calculation.country"),
        )),
        state: nullable(core.config_data("sales.taxes.default_destination_calculation.state")),
        postcode: nullable(core.config_data("sales.taxes.default_destination_calculation.post_code")),
    })
}

/// Port of `Webkul\Tax\Tax::isTaxApplicableInCurrentAddress`: hand `operation` the rate of the
/// category that applies at the address, if any.
pub async fn is_tax_applicable_in_current_address(
    tax_category: &TaxCategory,
    address: &TaxAddress,
    mut operation: impl FnMut(TaxRate) + Send,
) -> laravel::Result<()> {
    let Some(country) = address.country.as_deref().filter(|country| !country.is_empty()) else {
        return Ok(());
    };

    let rate_ids: Vec<u32> = TaxMap::query()
        .filter(TaxMap::tax_category_id.eq(tax_category.id))
        .pluck(TaxMap::tax_rate_id)
        .await?;

    let tax_rates = TaxRate::query()
        .filter(TaxRate::id.is_in(rate_ids))
        .filter(TaxRate::country.eq(country))
        .order_by(TaxRate::tax_rate.desc())
        .get()
        .await?;

    let state = address.state.clone().unwrap_or_default();
    let postcode = address.postcode.clone().unwrap_or_default();

    for rate in tax_rates {
        if !matches!(rate.state.trim(), "*" | "") && rate.state != state {
            continue;
        }

        let have_tax_rate = if !rate.is_zip {
            match rate.zip_code.as_deref() {
                None | Some("") | Some("0") | Some("*") => true,
                Some(zip_code) => php::compare_strings(zip_code, &postcode) == Ordering::Equal,
            }
        } else {
            let zip_from = rate.zip_from.clone().unwrap_or_default();
            let zip_to = rate.zip_to.clone().unwrap_or_default();

            php::compare_strings(&postcode, &zip_from) != Ordering::Less
                && php::compare_strings(&postcode, &zip_to) != Ordering::Greater
        };

        if have_tax_rate {
            operation(rate);

            break;
        }
    }

    Ok(())
}

/// The configured country, else `strtoupper(config('app.default_country'))`.
fn configured_country(configured: String) -> String {
    if !configured.is_empty() {
        return configured;
    }

    laravel::config()
        .section::<Bagisto>()
        .default_country
        .clone()
        .unwrap_or_default()
        .to_uppercase()
}

/// A configuration value as the address field holds it, `null` staying `None`.
fn nullable(value: Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => Some(core::config::display(&other)),
    }
}

/// `$that->items`.
fn items_of(that: &Value) -> impl Iterator<Item = &Value> {
    that.get("items").and_then(Value::as_array).into_iter().flatten()
}

/// `$that->selected_shipping_rate`, when there is one.
fn selected_shipping_rate(that: &Value) -> Option<&Value> {
    that.get("selected_shipping_rate").filter(|rate| rate.is_object())
}

/// `$item->applied_tax_rate.' ('.(string) round((float) $item->tax_percent, 4).'%)'`.
fn rate_label(item: &Value) -> String {
    format!(
        "{} ({}%)",
        core::config::display(&item["applied_tax_rate"]),
        php::float_to_string(php::round(number(item, "tax_percent"), TAX_RATE_PRECISION))
    )
}

/// `$asBase ? $item->base_tax_amount : $item->tax_amount`.
fn tax_amount_of(item: &Value, as_base: bool) -> f64 {
    number(item, if as_base { "base_tax_amount" } else { "tax_amount" })
}

/// `(float) $item->{$key}`.
fn number(item: &Value, key: &str) -> f64 {
    item.get(key).and_then(to_number).unwrap_or(0.0)
}
