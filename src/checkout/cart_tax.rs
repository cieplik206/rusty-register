//! Port of `packages/Webkul/Checkout/src/Helpers/CartTax.php`: the tax of a cart's items and of
//! its selected shipping rate.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::model::update;

use super::cart::UnsavedCartAddress;
use super::{decimal, float, float_or_zero};
use crate::models::checkout::{Cart, CartAddress, CartItem, CartShippingRate};
use crate::models::customer::CustomerAddress;
use crate::models::product::Product;
use crate::models::tax::{TaxCategory, TaxRate};
use crate::product::data::to_number;
use crate::product::types;
use crate::support::{core, php};
use crate::tax::{self, TaxAddress};

/// `CartTax::BASED_ON_SHIPPING_ORIGIN`.
pub const BASED_ON_SHIPPING_ORIGIN: &str = "shipping_origin";

/// `CartTax::BASED_ON_BILLING_ADDRESS`.
pub const BASED_ON_BILLING_ADDRESS: &str = "billing_address";

/// `CartTax::BASED_ON_SHIPPING_ADDRESS`.
pub const BASED_ON_SHIPPING_ADDRESS: &str = "shipping_address";

/// The amounts of a cart item the tax is worked out on.
struct ItemAmounts {
    quantity: f64,
    price: f64,
    base_price: f64,
    total: f64,
    base_total: f64,
    price_incl_tax: f64,
    base_price_incl_tax: f64,
    total_incl_tax: f64,
    base_total_incl_tax: f64,
    tax_percent: f64,
    tax_amount: f64,
    base_tax_amount: f64,
}

impl ItemAmounts {
    fn of(item: &CartItem) -> Self {
        Self {
            quantity: f64::from(item.quantity),
            price: float(&item.price),
            base_price: float(&item.base_price),
            total: float(&item.total),
            base_total: float(&item.base_total),
            price_incl_tax: float(&item.price_incl_tax),
            base_price_incl_tax: float(&item.base_price_incl_tax),
            total_incl_tax: float(&item.total_incl_tax),
            base_total_incl_tax: float(&item.base_total_incl_tax),
            tax_percent: float_or_zero(item.tax_percent.as_ref()),
            tax_amount: float_or_zero(item.tax_amount.as_ref()),
            base_tax_amount: float_or_zero(item.base_tax_amount.as_ref()),
        }
    }

    fn apply(&self, item: &mut CartItem, applied_tax_rate: Option<String>, tax_category_id: Option<u32>) {
        item.applied_tax_rate = applied_tax_rate;
        item.tax_category_id = tax_category_id;
        item.tax_percent = Some(decimal(self.tax_percent).round(4));
        item.tax_amount = Some(decimal(self.tax_amount).round(4));
        item.base_tax_amount = Some(decimal(self.base_tax_amount).round(4));
        item.price = decimal(self.price).round(4);
        item.base_price = decimal(self.base_price).round(4);
        item.total = decimal(self.total).round(4);
        item.base_total = decimal(self.base_total).round(4);
        item.price_incl_tax = decimal(self.price_incl_tax).round(4);
        item.base_price_incl_tax = decimal(self.base_price_incl_tax).round(4);
        item.total_incl_tax = decimal(self.total_incl_tax).round(4);
        item.base_total_incl_tax = decimal(self.base_total_incl_tax).round(4);
    }
}

/// Port of `CartTax::calculateItemsTax`: tax every item of the cart at the rate of its category
/// that applies at its tax address.
pub async fn calculate_items_tax(cart: &Cart, unsaved_address: Option<&UnsavedCartAddress>) -> laravel::Result<()> {
    let mut items = cart.items().order_by(CartItem::id).get().await?;
    tax_items(cart, unsaved_address, &mut items).await?;
    for item in items {
        update!(CartItem::query().filter(CartItem::id.eq(item.id)) {
            applied_tax_rate: item.applied_tax_rate,
            tax_category_id: item.tax_category_id,
            tax_percent: item.tax_percent,
            tax_amount: item.tax_amount,
            base_tax_amount: item.base_tax_amount,
            price: item.price,
            base_price: item.base_price,
            total: item.total,
            base_total: item.base_total,
            price_incl_tax: item.price_incl_tax,
            base_price_incl_tax: item.base_price_incl_tax,
            total_incl_tax: item.total_incl_tax,
            base_total_incl_tax: item.base_total_incl_tax,
        })
        .await?;
    }
    Ok(())
}

pub(super) async fn tax_items(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
    items: &mut [CartItem],
) -> laravel::Result<()> {
    let mut tax_categories: HashMap<u32, Option<TaxCategory>> = HashMap::new();
    for item in items {
        let Some(tax_category_id) = item_tax_category_id(item).await? else {
            untax_item(item).await?;

            continue;
        };

        if let Entry::Vacant(entry) = tax_categories.entry(tax_category_id) {
            entry.insert(TaxCategory::find(tax_category_id).await?);
        }

        let Some(tax_category) = tax_categories[&tax_category_id].clone() else {
            untax_item(item).await?;

            continue;
        };

        let address = item_tax_address(cart, unsaved_address, item).await?;

        let mut amounts = ItemAmounts::of(item);
        amounts.tax_percent = 0.0;
        amounts.tax_amount = 0.0;
        amounts.base_tax_amount = 0.0;

        let mut applied: Option<TaxRate> = None;
        tax::is_tax_applicable_in_current_address(&tax_category, &address, |rate| applied = Some(rate)).await?;

        let mut applied_tax_rate = None;
        let mut item_tax_category_id = item.tax_category_id;

        if let Some(rate) = applied {
            applied_tax_rate = Some(rate.identifier.clone());
            item_tax_category_id = Some(tax_category_id);
            amounts.tax_percent = float(&rate.tax_rate);

            if tax::is_inclusive_tax_product_prices().await? {
                apply_inclusive_item_tax(&mut amounts, item, &rate).await?;
            } else {
                apply_exclusive_item_tax(&mut amounts, item, &rate).await?;
            }
        }

        if applied_tax_rate.as_deref().is_none_or(str::is_empty) {
            amounts.price_incl_tax = amounts.price;
            amounts.base_price_incl_tax = amounts.base_price;

            amounts.total_incl_tax = amounts.total;
            amounts.base_total_incl_tax = amounts.base_total;
        }

        amounts.apply(item, applied_tax_rate, item_tax_category_id);
    }

    Ok(())
}

/// Port of `CartTax::calculateShippingTax`: tax the selected shipping rate at the rate of the
/// shipping tax category that applies at the shipping tax address.
pub async fn calculate_shipping_tax(cart: &Cart, unsaved_address: Option<&UnsavedCartAddress>) -> laravel::Result<()> {
    let Some(mut shipping_rate) = cart.selected_shipping_rate().await? else {
        return Ok(());
    };

    tax_rate(cart, unsaved_address, &mut shipping_rate).await?;
    let rate = shipping_rate.clone();
    update!(shipping_rate {
        applied_tax_rate: rate.applied_tax_rate,
        tax_percent: rate.tax_percent,
        tax_amount: rate.tax_amount,
        base_tax_amount: rate.base_tax_amount,
        price: rate.price,
        base_price: rate.base_price,
        price_incl_tax: rate.price_incl_tax,
        base_price_incl_tax: rate.base_price_incl_tax,
    })
    .await
}

pub(super) async fn tax_rate(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
    shipping_rate: &mut CartShippingRate,
) -> laravel::Result<()> {
    let core = core::load().await?;

    let tax_category_id = core.config_data("sales.taxes.categories.shipping");
    let tax_category = match to_number(&tax_category_id).filter(|id| *id != 0.0) {
        Some(id) => TaxCategory::find(id as u32).await?,
        None => {
            untax_shipping_rate(shipping_rate).await?;

            return Ok(());
        }
    };

    let Some(tax_category) = tax_category else {
        untax_shipping_rate(shipping_rate).await?;

        return Ok(());
    };

    let address = shipping_tax_address(cart, unsaved_address).await?;

    let mut tax_percent = 0.0;
    let mut tax_amount = 0.0;
    let mut base_tax_amount = 0.0;
    let mut price = shipping_rate.price.unwrap_or_default();
    let mut base_price = shipping_rate.base_price.unwrap_or_default();
    let mut price_incl_tax = float(&shipping_rate.price_incl_tax);
    let mut base_price_incl_tax = float(&shipping_rate.base_price_incl_tax);

    let mut applied: Option<TaxRate> = None;
    tax::is_tax_applicable_in_current_address(&tax_category, &address, |rate| applied = Some(rate)).await?;

    let mut applied_tax_rate = None;

    if let Some(rate) = applied {
        applied_tax_rate = Some(rate.identifier.clone());
        tax_percent = float(&rate.tax_rate);

        let rate = float(&rate.tax_rate);

        if tax::is_inclusive_tax_shipping_prices().await? {
            let mut taxable_price = price_incl_tax;
            let mut base_taxable_price = base_price_incl_tax;

            if tax::is_included_tax_reduced_by_discount().await? {
                taxable_price -= float(&shipping_rate.discount_amount);
                base_taxable_price -= float(&shipping_rate.base_discount_amount);
            }

            tax_amount = php::round((taxable_price * rate) / (100.0 + rate), 4);
            base_tax_amount = php::round((base_taxable_price * rate) / (100.0 + rate), 4);

            price = price_incl_tax - tax_amount;
            base_price = base_price_incl_tax - base_tax_amount;
        } else {
            let mut taxable_price = price;
            let mut base_taxable_price = base_price;

            if is_tax_applied_after_discount().await? {
                taxable_price -= float(&shipping_rate.discount_amount);
                base_taxable_price -= float(&shipping_rate.base_discount_amount);
            }

            tax_amount = php::round((taxable_price * rate) / 100.0, 4);
            base_tax_amount = php::round((base_taxable_price * rate) / 100.0, 4);

            price_incl_tax = price + tax_amount;
            base_price_incl_tax = base_price + base_tax_amount;
        }
    }

    if applied_tax_rate.as_deref().is_none_or(str::is_empty) {
        price_incl_tax = price;
        base_price_incl_tax = base_price;
    }

    shipping_rate.applied_tax_rate = applied_tax_rate;
    shipping_rate.tax_percent = decimal(tax_percent);
    shipping_rate.tax_amount = decimal(tax_amount).round(4);
    shipping_rate.base_tax_amount = decimal(base_tax_amount).round(4);
    shipping_rate.price = Some(php::round(price, 4));
    shipping_rate.base_price = Some(php::round(base_price, 4));
    shipping_rate.price_incl_tax = decimal(price_incl_tax).round(4);
    shipping_rate.base_price_incl_tax = decimal(base_price_incl_tax).round(4);
    Ok(())
}

/// Port of `CartTax::itemTaxCategoryId`: the item's own tax category, else its product's, else
/// the store's product tax category, whichever still exists first.
async fn item_tax_category_id(item: &CartItem) -> laravel::Result<Option<u32>> {
    let product_tax_category_id = match Product::find(item.product_id).await? {
        Some(product) => to_number(&product.attribute_value("tax_category_id").await?),
        None => None,
    };
    let configured = to_number(&core::load().await?.config_data("sales.taxes.categories.product"));

    let candidates = [item.tax_category_id.map(f64::from), product_tax_category_id, configured];

    for candidate in candidates.into_iter().flatten() {
        if candidate != 0.0 && TaxCategory::find(candidate as u32).await?.is_some() {
            return Ok(Some(candidate as u32));
        }
    }

    Ok(None)
}

/// Port of `CartTax::applyInclusiveItemTax`: take the tax out of the item's price.
///
/// The discount is an amount including tax. Where it reduces the tax, the net total is what is left
/// of the undiscounted price, so that net total, tax and discount still make what the buyer pays.
async fn apply_inclusive_item_tax(amounts: &mut ItemAmounts, item: &CartItem, rate: &TaxRate) -> laravel::Result<()> {
    let rate = float(&rate.tax_rate);

    let mut taxable_total = amounts.total_incl_tax;
    let mut base_taxable_total = amounts.base_total_incl_tax;

    if tax::is_included_tax_reduced_by_discount().await? {
        taxable_total -= float(&item.discount_amount);
        base_taxable_total -= float(&item.base_discount_amount);
    }

    amounts.tax_amount = php::round((taxable_total * rate) / (100.0 + rate), 4);
    amounts.base_tax_amount = php::round((base_taxable_total * rate) / (100.0 + rate), 4);

    amounts.total = amounts.total_incl_tax - amounts.tax_amount;
    amounts.base_total = amounts.base_total_incl_tax - amounts.base_tax_amount;

    amounts.price = amounts.total / amounts.quantity;
    amounts.base_price = amounts.base_total / amounts.quantity;

    Ok(())
}

/// Port of `CartTax::applyExclusiveItemTax`: add the tax on top of the item's price.
async fn apply_exclusive_item_tax(amounts: &mut ItemAmounts, item: &CartItem, rate: &TaxRate) -> laravel::Result<()> {
    let rate = float(&rate.tax_rate);

    let mut taxable_total = amounts.total;
    let mut base_taxable_total = amounts.base_total;

    if is_tax_applied_after_discount().await? {
        taxable_total -= float(&item.discount_amount);
        base_taxable_total -= float(&item.base_discount_amount);
    }

    amounts.tax_amount = php::round((taxable_total * rate) / 100.0, 4);
    amounts.base_tax_amount = php::round((base_taxable_total * rate) / 100.0, 4);

    amounts.total_incl_tax = amounts.total + amounts.tax_amount;
    amounts.base_total_incl_tax = amounts.base_total + amounts.base_tax_amount;

    amounts.price_incl_tax = amounts.price + (amounts.tax_amount / amounts.quantity);
    amounts.base_price_incl_tax = amounts.base_price + (amounts.base_tax_amount / amounts.quantity);

    Ok(())
}

/// Port of `CartTax::untaxItem`: clear the tax of an item no tax category applies to.
async fn untax_item(item: &mut CartItem) -> laravel::Result<()> {
    if item.applied_tax_rate.as_deref().is_none_or(str::is_empty) && float_or_zero(item.tax_amount.as_ref()) == 0.0 {
        return Ok(());
    }

    let mut amounts = ItemAmounts::of(item);
    amounts.tax_percent = 0.0;
    amounts.tax_amount = 0.0;
    amounts.base_tax_amount = 0.0;

    if tax::is_inclusive_tax_product_prices().await? {
        amounts.price = amounts.price_incl_tax;
        amounts.base_price = amounts.base_price_incl_tax;

        amounts.total = amounts.total_incl_tax;
        amounts.base_total = amounts.base_total_incl_tax;
    } else {
        amounts.price_incl_tax = amounts.price;
        amounts.base_price_incl_tax = amounts.base_price;

        amounts.total_incl_tax = amounts.total;
        amounts.base_total_incl_tax = amounts.base_total;
    }

    let tax_category_id = item.tax_category_id;

    amounts.apply(item, None, tax_category_id);
    Ok(())
}

/// Port of `CartTax::untaxShippingRate`: clear the tax of a shipping rate no tax category
/// applies to.
async fn untax_shipping_rate(shipping_rate: &mut CartShippingRate) -> laravel::Result<()> {
    if shipping_rate.applied_tax_rate.as_deref().is_none_or(str::is_empty) && float(&shipping_rate.tax_amount) == 0.0 {
        return Ok(());
    }

    let mut price = shipping_rate.price.unwrap_or_default();
    let mut base_price = shipping_rate.base_price.unwrap_or_default();
    let mut price_incl_tax = float(&shipping_rate.price_incl_tax);
    let mut base_price_incl_tax = float(&shipping_rate.base_price_incl_tax);

    if tax::is_inclusive_tax_shipping_prices().await? {
        price = price_incl_tax;
        base_price = base_price_incl_tax;
    } else {
        price_incl_tax = price;
        base_price_incl_tax = base_price;
    }

    shipping_rate.applied_tax_rate = None;
    shipping_rate.tax_percent = decimal(0.0);
    shipping_rate.tax_amount = decimal(0.0);
    shipping_rate.base_tax_amount = decimal(0.0);
    shipping_rate.price = Some(price);
    shipping_rate.base_price = Some(base_price);
    shipping_rate.price_incl_tax = decimal(price_incl_tax);
    shipping_rate.base_price_incl_tax = decimal(base_price_incl_tax);
    Ok(())
}

/// Port of `CartTax::itemTaxAddress`: the address the item is taxed at, by the configured basis.
async fn item_tax_address(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
    item: &CartItem,
) -> laravel::Result<TaxAddress> {
    let calculation_based_on = core::load().await?.config_str("sales.taxes.calculation.based_on");

    let address = if calculation_based_on == BASED_ON_SHIPPING_ORIGIN {
        Some(tax::get_shipping_origin_address().await?)
    } else if calculation_based_on == BASED_ON_SHIPPING_ADDRESS {
        let stockable = match Product::find(item.product_id).await? {
            Some(product) => types::is_stockable(&product.r#type),
            None => false,
        };

        if stockable {
            shipping_address(cart, unsaved_address).await?
        } else {
            billing_address(cart, unsaved_address).await?
        }
    } else if calculation_based_on == BASED_ON_BILLING_ADDRESS {
        billing_address(cart, unsaved_address).await?
    } else {
        None
    };

    fallback_tax_address(cart, address).await
}

/// Port of `CartTax::shippingTaxAddress`: the address the shipping is taxed at.
async fn shipping_tax_address(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
) -> laravel::Result<TaxAddress> {
    let calculation_based_on = core::load().await?.config_str("sales.taxes.calculation.based_on");

    let address = if calculation_based_on == BASED_ON_SHIPPING_ORIGIN {
        Some(tax::get_shipping_origin_address().await?)
    } else if cart.have_stockable_items().await? && calculation_based_on == BASED_ON_SHIPPING_ADDRESS {
        shipping_address(cart, unsaved_address).await?
    } else if calculation_based_on == BASED_ON_BILLING_ADDRESS {
        billing_address(cart, unsaved_address).await?
    } else {
        None
    };

    fallback_tax_address(cart, address).await
}

/// Port of `CartTax::fallbackTaxAddress`: the customer's default address, else the configured
/// default destination, when the basis gave no address.
async fn fallback_tax_address(cart: &Cart, address: Option<TaxAddress>) -> laravel::Result<TaxAddress> {
    if let Some(address) = address {
        return Ok(address);
    }

    if let Some(customer_id) = cart.customer_id
        && let Some(address) = CustomerAddress::query()
            .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
            .filter(CustomerAddress::customer_id.eq(customer_id))
            .filter(CustomerAddress::default_address.eq(true))
            .first()
            .await?
    {
        return Ok(TaxAddress {
            country: address.country,
            state: address.state,
            postcode: address.postcode,
        });
    }

    tax::get_default_address().await
}

/// Port of `CartTax::isTaxAppliedAfterDiscount`.
async fn is_tax_applied_after_discount() -> laravel::Result<bool> {
    Ok(core::load().await?.config_str("sales.taxes.calculation.apply_tax_on") == "after_discount")
}

/// `$cart->shipping_address`: the unsaved address set on the cart, else its saved one.
async fn shipping_address(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
) -> laravel::Result<Option<TaxAddress>> {
    match unsaved_address {
        Some(address) => Ok(Some(address.tax_address())),
        None => Ok(cart_address(cart.shipping_address().first().await?)),
    }
}

/// `$cart->billing_address`: the unsaved address set on the cart, else its saved one.
async fn billing_address(
    cart: &Cart,
    unsaved_address: Option<&UnsavedCartAddress>,
) -> laravel::Result<Option<TaxAddress>> {
    match unsaved_address {
        Some(address) => Ok(Some(address.tax_address())),
        None => Ok(cart_address(cart.billing_address().first().await?)),
    }
}

/// The tax fields of a cart address.
fn cart_address(address: Option<CartAddress>) -> Option<TaxAddress> {
    address.map(|address| TaxAddress {
        country: address.country,
        state: address.state,
        postcode: address.postcode,
    })
}
