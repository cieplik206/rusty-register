//! A delivery choice is a preference. Only today's offers can supply a price.
use laravel::numeric::Decimal;
use serde::Serialize;

use super::cart::Cart;
use super::{cart_tax, decimal};
use crate::cart_rule::helper;
use crate::models::checkout::{Cart as CartModel, CartItem, CartShippingRate};
use crate::models::product::Product;
use crate::product::type_instance::{is_cart_item_inactive, type_instance};
use crate::product::types;
use crate::shipping;
use crate::support::core;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Delivery {
    NotRequired,
    AwaitingAddress,
    AwaitingChoice,
    Unavailable,
    Failed,
    Paid,
    Free,
}

pub struct Offer {
    pub rate: CartShippingRate,
    pub charge: Decimal,
    pub payable: Decimal,
}

pub struct Quote {
    pub cart: CartModel,
    pub items: Vec<CartItem>,
    pub delivery: Delivery,
    pub offers: Vec<Offer>,
    pub goods_after_discount: Decimal,
}

impl Quote {
    pub fn selected(&self) -> Option<&Offer> {
        if !matches!(self.delivery, Delivery::Paid | Delivery::Free) {
            return None;
        }
        self.offers
            .iter()
            .find(|offer| Some(&offer.rate.method) == self.cart.shipping_method.as_ref())
    }

    pub fn suggested(&self) -> Option<&Offer> {
        self.offers.iter().min_by_key(|offer| &offer.charge)
    }

    pub fn methods(&self) -> shipping::CollectedRates {
        shipping::CollectedRates {
            shipping_methods: shipping::grouped_all_shipping_rates(
                self.offers.iter().map(|o| o.rate.clone()).collect(),
            ),
        }
    }
}

/// Gross goods only, in the base currency. Round once after all line discounts.
pub fn goods_after_discount(items: &[CartItem], precision: u32) -> Decimal {
    items
        .iter()
        .map(|item| &item.base_total_incl_tax - &item.base_discount_amount)
        .sum::<Decimal>()
        .round(precision.into())
}

impl Cart {
    /// Read-only estimate. A missing address permits suggestions but never a confirmed charge.
    pub async fn quote(&self) -> laravel::Result<Option<Quote>> {
        let Some(cart) = self.get_cart().await? else {
            return Ok(None);
        };
        let rows = cart.items().order_by(CartItem::id).get().await?;
        let mut items = Vec::with_capacity(rows.len());
        let core = core::load().await?;
        let inclusive = crate::tax::is_inclusive_tax_product_prices().await?;
        for mut item in rows {
            let base = if item.r#type.as_deref() == Some("configurable") {
                let Some(price) = crate::product::configurable_cart::variant_price(&item).await? else {
                    continue;
                };
                price
            } else if is_cart_item_inactive(&item).await? {
                continue;
            } else if let Some(price) = &item.custom_price {
                price.clone()
            } else if matches!(item.r#type.as_deref(), Some("simple" | "virtual")) {
                let product = Product::find_or_fail(item.product_id).await?;
                decimal(type_instance(&product).cart_base_price(&item).await?).round(4)
            } else if inclusive {
                item.base_price_incl_tax.clone()
            } else {
                item.base_price.clone()
            };
            let total = &base * Decimal::from(item.quantity);
            item.price = decimal(core.convert_price(super::float(&base), None).await?).round(4);
            item.total = decimal(core.convert_price(super::float(&total), None).await?).round(4);
            item.base_price = base;
            item.base_total = total;
            item.price_incl_tax = item.price.clone();
            item.total_incl_tax = item.total.clone();
            item.base_price_incl_tax = item.base_price.clone();
            item.base_total_incl_tax = item.base_total.clone();
            items.push(item);
        }
        helper::rules(&cart).await?.preview(&mut items).await?;
        cart_tax::tax_items(&cart, self.unsaved_address().as_ref(), &mut items).await?;
        self.price(cart, items).await.map(Some)
    }

    pub(super) async fn price(&self, mut cart: CartModel, items: Vec<CartItem>) -> laravel::Result<Quote> {
        let core = core::load().await?;
        let digits = core.current_currency().map_or(2, |c| c.decimal);
        let base_digits = core.base_currency().map_or(2, |c| c.decimal);
        let goods_after_discount = goods_after_discount(&items, base_digits);
        let precision = i64::from(digits);
        let base_precision = i64::from(base_digits);
        let subtotal: Decimal = items.iter().map(|i| &i.total).sum();
        let base_subtotal: Decimal = items.iter().map(|i| &i.base_total).sum();
        let tax: Decimal = items.iter().filter_map(|i| i.tax_amount.as_ref()).sum();
        let base_tax: Decimal = items.iter().filter_map(|i| i.base_tax_amount.as_ref()).sum();
        let discounts: Decimal = items.iter().map(|i| &i.discount_amount).sum();
        let base_discounts: Decimal = items.iter().map(|i| &i.base_discount_amount).sum();
        let goods = &subtotal + &tax - &discounts;
        let base_goods = &base_subtotal + &base_tax - &base_discounts;

        cart.cart_currency_code = Some(core.current_currency_code());
        cart.items_count = Some(items.len() as i32);
        cart.items_qty = Some(items.iter().map(|i| Decimal::from(i.quantity)).sum());
        cart.sub_total = Some(subtotal.round(precision));
        cart.base_sub_total = Some(base_subtotal.round(base_precision));
        cart.sub_total_incl_tax = items
            .iter()
            .map(|i| &i.total_incl_tax)
            .sum::<Decimal>()
            .round(precision);
        cart.base_sub_total_incl_tax = items
            .iter()
            .map(|i| &i.base_total_incl_tax)
            .sum::<Decimal>()
            .round(base_precision);
        cart.shipping_amount = Decimal::default();
        cart.base_shipping_amount = Decimal::default();
        cart.shipping_amount_incl_tax = Decimal::default();
        cart.base_shipping_amount_incl_tax = Decimal::default();
        cart.tax_total = Some(tax.clone());
        cart.base_tax_total = Some(base_tax.clone());
        cart.discount_amount = Some(discounts.round(precision));
        cart.base_discount_amount = Some(base_discounts.round(base_precision));
        cart.grand_total = Some(goods.round(precision));
        cart.base_grand_total = Some(base_goods.round(base_precision));

        let mut offers = Vec::new();
        let address = self.unsaved_address();
        let mut delivery = Delivery::NotRequired;
        if items
            .iter()
            .any(|item| types::is_stockable(item.r#type.as_deref().unwrap_or("simple")))
        {
            let addressed = address.is_some() || cart.shipping_address().first().await?.is_some();
            let rates = match shipping::rates_for(self, &goods_after_discount).await {
                Ok(rates) => {
                    delivery = if !addressed {
                        Delivery::AwaitingAddress
                    } else if rates.is_empty() || cart.shipping_method.is_some() {
                        Delivery::Unavailable
                    } else {
                        Delivery::AwaitingChoice
                    };
                    rates
                }
                Err(error) => {
                    tracing::warn!(%error, "Shipping quote failed");
                    delivery = Delivery::Failed;
                    Vec::new()
                }
            };
            let mut rules = helper::rules(&cart).await?;
            for mut rate in rates {
                let applied = rules.discount_shipping(&mut rate, &items).await?;
                cart_tax::tax_rate(&cart, address.as_ref(), &mut rate).await?;
                let cost = &rate.price_incl_tax - &rate.discount_amount;
                let charge = cost.round(precision);
                let payable = (&goods + cost).round(precision);
                if addressed && cart.shipping_method.as_ref() == Some(&rate.method) {
                    delivery = if charge.is_zero() {
                        Delivery::Free
                    } else {
                        Delivery::Paid
                    };
                    cart.applied_cart_rule_ids = applied;
                    cart.shipping_amount = decimal(rate.price.unwrap_or_default()).round(4);
                    cart.base_shipping_amount = decimal(rate.base_price.unwrap_or_default()).round(4);
                    cart.shipping_amount_incl_tax = rate.price_incl_tax.clone();
                    cart.base_shipping_amount_incl_tax = rate.base_price_incl_tax.clone();
                    cart.tax_total = Some(&tax + &rate.tax_amount);
                    cart.base_tax_total = Some(&base_tax + &rate.base_tax_amount);
                    cart.discount_amount = Some((&discounts + &rate.discount_amount).round(precision));
                    cart.base_discount_amount =
                        Some((&base_discounts + &rate.base_discount_amount).round(base_precision));
                    cart.grand_total = Some(payable.clone());
                    cart.base_grand_total = Some(
                        (&base_goods + &rate.base_price_incl_tax - &rate.base_discount_amount).round(base_precision),
                    );
                }
                offers.push(Offer { rate, charge, payable });
            }
        }
        Ok(Quote {
            cart,
            items,
            delivery,
            offers,
            goods_after_discount,
        })
    }
}
