//! Bagisto's product types (`Webkul\Product\Type\*`), the behaviour a product's `type` selects,
//! and their price indexers (`Webkul\Product\Helpers\Indexers\Price\*`).

use laravel::numeric::Decimal;
use laravel::time::civil;

use super::data::{Loader, ProductData, current_core};
use crate::models::product::Product;
use crate::support::core;
use crate::support::php;
use crate::support::translator::trans;

/// `config('product_types')`, in order.
pub const PRODUCT_TYPES: [&str; 7] = [
    "simple",
    "configurable",
    "grouped",
    "bundle",
    "downloadable",
    "virtual",
    "booking",
];

/// `$typeInstance->isInventoryManageable()`.
pub fn is_inventory_manageable(product_type: &str) -> bool {
    !skip_attributes(product_type).contains(&"manage_stock")
}

/// `$typeInstance->isStockable()` of the type named `product_type`: whether its products keep
/// stock and ship.
pub fn is_stockable(product_type: &str) -> bool {
    !matches!(product_type, "virtual" | "downloadable" | "booking")
}

/// `$typeInstance->isComposite()`.
pub fn is_composite(product_type: &str) -> bool {
    matches!(product_type, "configurable" | "grouped" | "bundle")
}

/// `ProductType::hasVariants($type)` (`$typeInstance->hasVariants()`).
pub fn has_variants(product_type: &str) -> bool {
    product_type == "configurable"
}

/// `$typeInstance->isChildrenCalculated()`.
pub fn is_children_calculated(product_type: &str) -> bool {
    product_type == "bundle"
}

/// `$typeInstance->showQuantityBox()`.
pub fn show_quantity_box(product_type: &str) -> bool {
    matches!(
        product_type,
        "simple" | "virtual" | "configurable" | "bundle" | "booking"
    )
}

/// `$typeInstance->canBeAddedToCartWithoutOptions()`, before a simple or virtual product's
/// customizable options are considered.
pub fn can_be_added_to_cart_without_options(product_type: &str) -> bool {
    !matches!(
        product_type,
        "configurable" | "grouped" | "bundle" | "downloadable" | "booking"
    )
}

/// `$typeInstance->priceRuleCanBeApplied()`.
pub fn price_rule_can_be_applied(product_type: &str) -> bool {
    !matches!(product_type, "grouped" | "bundle")
}

/// `catalog.inventory.stock_options.back_orders`.
fn back_orders_allowed() -> bool {
    current_core().config_flag("catalog.inventory.stock_options.back_orders")
}

/// `$typeInstance->totalQuantity()`: the product's inventory index in the current channel.
pub fn total_quantity(data: &ProductData) -> i32 {
    if data.product.r#type == "configurable" {
        // `Configurable::totalQuantity` reads `->qty` off each variant's integer total, which is
        // always null in PHP, so the total stays 0.
        return 0;
    }

    let Some(channel_id) = current_core().current_channel().map(|channel| channel.id) else {
        return 0;
    };

    data.inventory_indices
        .iter()
        .find(|index| index.channel_id == channel_id)
        .map_or(0, |index| index.qty)
}

/// `$typeInstance->haveSufficientQuantity($qty)`.
pub fn have_sufficient_quantity(data: &ProductData, qty: i32) -> bool {
    if data.sale_held {
        return false;
    }
    match data.product.r#type.as_str() {
        "simple" => {
            if !data.flag("manage_stock") {
                return true;
            }

            qty <= total_quantity(data) || back_orders_allowed()
        }
        "virtual" => {
            if !data.flag("manage_stock") {
                return true;
            }

            qty <= total_quantity(data)
        }
        "configurable" => data
            .variants()
            .iter()
            .any(|variant| have_sufficient_quantity(variant, qty)),
        "grouped" => data
            .grouped_products()
            .iter()
            .any(|(_, associated)| have_sufficient_quantity(associated, qty)),
        "bundle" => data.bundle_options().iter().all(|option| {
            !option.option.is_required
                || option
                    .products
                    .iter()
                    .any(|(link, product)| have_sufficient_quantity(product, link.qty * qty))
        }),
        _ => true,
    }
}

/// `$typeInstance->isSaleable()`.
pub fn is_saleable(data: &ProductData) -> bool {
    if data.sale_held {
        return false;
    }
    match data.product.r#type.as_str() {
        "configurable" => data.variants().iter().any(is_saleable),
        "grouped" => {
            data.flag("status")
                && data
                    .grouped_products()
                    .iter()
                    .any(|(_, associated)| is_saleable(associated))
        }
        "downloadable" => data.flag("status") && data.downloadable_links_count > 0,
        "booking" => crate::booking_product::cart::is_saleable(data.flag("status"), data.booking.as_ref()),
        _ => data.flag("status") && have_sufficient_quantity(data, 1),
    }
}

/// `Core::isEmptyDate($date)`.
fn is_empty_date(date: Option<&str>) -> bool {
    date.is_none_or(|date| date.chars().all(|character| matches!(character, ' ' | '0' | ':' | '-')))
}

/// `core()->isChannelDateInInterval($dateFrom, $dateTo)`: whether today, in the current channel's
/// timezone, falls within the dates.
pub fn is_channel_date_in_interval(date_from: Option<&str>, date_to: Option<&str>) -> bool {
    let core = current_core();
    let timezone = core
        .current_channel()
        .and_then(|channel| channel.timezone.clone())
        .filter(|timezone| !timezone.is_empty())
        .unwrap_or_else(php::timezone);

    let now = laravel::now();
    let today = now.in_tz(&timezone).unwrap_or(now).date();

    let parse = |date: &str| {
        php::parse_date(date)
            .map(|parsed| parsed.date())
            .or_else(|| date.get(..10).and_then(|date| date.parse::<civil::Date>().ok()))
    };

    if !is_empty_date(date_from)
        && let Some(from) = date_from.and_then(parse)
        && today < from
    {
        return false;
    }

    if !is_empty_date(date_to)
        && let Some(to) = date_to.and_then(parse)
        && today > to
    {
        return false;
    }

    true
}

/// `Carbon::now()->format('Y-m-d')`: today in the application timezone.
pub fn today() -> civil::Date {
    php::now().date()
}

/// The prices one `product_price_indices` row holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PriceIndices {
    pub min_price: f64,
    pub regular_min_price: f64,
    pub max_price: f64,
    pub regular_max_price: f64,
}

/// Port of `Webkul\Product\Helpers\Indexers\Price\AbstractType` and the per-type price indexers,
/// bound to a channel and a customer group.
#[derive(Clone, Copy, Debug)]
pub struct PriceIndexer {
    pub channel_id: u32,
    pub customer_group_id: u32,
}

impl PriceIndexer {
    pub fn new(channel_id: u32, customer_group_id: u32) -> Self {
        Self {
            channel_id,
            customer_group_id,
        }
    }

    /// `getIndices()`.
    pub fn indices(&self, data: &ProductData) -> PriceIndices {
        match data.product.r#type.as_str() {
            "configurable" => {
                let variants = priced_variants(data);
                let minimal: Vec<f64> = variants
                    .iter()
                    .map(|variant| self.minimal_price(variant, None))
                    .collect();
                let regular: Vec<f64> = variants.iter().map(|variant| variant.price()).collect();

                PriceIndices {
                    min_price: min_or_zero(&minimal),
                    regular_min_price: min_or_zero(&regular),
                    max_price: max_or_zero(&minimal),
                    regular_max_price: max_or_zero(&regular),
                }
            }
            "grouped" => {
                let minimal: Vec<f64> = data
                    .grouped_products()
                    .iter()
                    .map(|(_, associated)| self.minimal_price(associated, None))
                    .collect();
                let regular: Vec<f64> = data
                    .grouped_products()
                    .iter()
                    .map(|(_, associated)| associated.price())
                    .collect();

                PriceIndices {
                    min_price: min_or_zero(&minimal),
                    regular_min_price: min_or_zero(&regular),
                    max_price: max_or_zero(&minimal),
                    regular_max_price: max_or_zero(&regular),
                }
            }
            "bundle" => PriceIndices {
                min_price: self.bundle_minimal_price(data, true),
                regular_min_price: self.bundle_minimal_price(data, false),
                max_price: self.bundle_maximum_price(data, true),
                regular_max_price: self.bundle_maximum_price(data, false),
            },
            _ => {
                let min_price = self.minimal_price(data, None);

                PriceIndices {
                    min_price,
                    regular_min_price: data.price(),
                    max_price: min_price,
                    regular_max_price: data.price(),
                }
            }
        }
    }

    /// `getMinimalPrice($qty)`.
    pub fn minimal_price(&self, data: &ProductData, qty: Option<i32>) -> f64 {
        match data.product.r#type.as_str() {
            "configurable" => min_or_zero(
                &priced_variants(data)
                    .into_iter()
                    .map(|variant| self.minimal_price(variant, None))
                    .collect::<Vec<_>>(),
            ),
            "grouped" => min_or_zero(
                &data
                    .grouped_products()
                    .iter()
                    .map(|(_, associated)| self.minimal_price(associated, None))
                    .collect::<Vec<_>>(),
            ),
            "bundle" => self.bundle_minimal_price(data, true),
            _ => self.abstract_minimal_price(data, qty),
        }
    }

    /// `AbstractType::getMinimalPrice($qty)`: the lowest of the special price in force, the
    /// catalog rule price and the customer group price.
    fn abstract_minimal_price(&self, data: &ProductData, qty: Option<i32>) -> f64 {
        let price = data.price();
        let customer_group_price = self.customer_group_price(data, qty.unwrap_or(1));
        let rule_price = self.catalog_rule_price(data);
        let special_price = data.number("special_price");

        if special_price.is_none_or(|special_price| special_price == 0.0)
            && rule_price.is_none()
            && customer_group_price == price
        {
            return price;
        }

        let in_interval = || {
            is_channel_date_in_interval(
                data.text("special_price_from").as_deref(),
                data.text("special_price_to").as_deref(),
            )
        };

        let discounted_price = match (special_price.filter(|special_price| *special_price != 0.0), rule_price) {
            (None, Some(rule_price)) => rule_price.min(price),
            (None, None) => price,
            (Some(special_price), Some(rule_price)) => {
                if in_interval() {
                    rule_price.min(special_price)
                } else {
                    rule_price
                }
            }
            (Some(special_price), None) => {
                if in_interval() {
                    special_price
                } else {
                    price
                }
            }
        };

        discounted_price.min(customer_group_price)
    }

    /// `AbstractType::getCustomerGroupPrice($qty)` of the price indexer.
    pub fn customer_group_price(&self, data: &ProductData, qty: i32) -> f64 {
        let price = data.price();
        let prices: Vec<_> = data
            .customer_group_prices
            .iter()
            .filter(|group_price| {
                group_price.customer_group_id == Some(self.customer_group_id) || group_price.customer_group_id.is_none()
            })
            .collect();

        if prices.is_empty() {
            return price;
        }

        let mut last_qty = 1;
        let mut last_price = price;

        for group_price in prices {
            if group_price.qty > qty || group_price.qty < last_qty {
                continue;
            }

            let value = group_price.value.to_f64().unwrap_or_default();

            if group_price.value_type == "discount" {
                if (0.0..=100.0).contains(&value) {
                    last_price = price - (price * value) / 100.0;
                    last_qty = group_price.qty;
                }
            } else if value >= 0.0 && value < last_price {
                last_price = value;
                last_qty = group_price.qty;
            }
        }

        last_price
    }

    /// `getCatalogRulePrice()`: today's catalog rule price in the channel for the group.
    fn catalog_rule_price(&self, data: &ProductData) -> Option<f64> {
        let today = today();

        data.catalog_rule_prices
            .iter()
            .find(|rule_price| {
                rule_price.customer_group_id == self.customer_group_id
                    && rule_price.channel_id == self.channel_id
                    && rule_price.rule_date == today
            })
            .and_then(|rule_price| rule_price.price.to_f64())
    }

    /// `Bundle::getOptionProductsPrices($option, $minPrice)`.
    fn bundle_option_products_prices(&self, option: &super::data::BundleOption, min_price: bool) -> Vec<f64> {
        option
            .products
            .iter()
            .filter(|(_, product)| is_saleable(product))
            .map(|(link, product)| {
                f64::from(link.qty)
                    * if min_price {
                        self.minimal_price(product, None)
                    } else {
                        product.price()
                    }
            })
            .collect()
    }

    /// `Bundle::getMinimalPrice()` and `getRegularMinimalPrice()`: the cheapest selection of every
    /// required option, or the cheapest option when none is required.
    fn bundle_minimal_price(&self, data: &ProductData, min_price: bool) -> f64 {
        let have_required_options = data.bundle_options().iter().any(|option| option.option.is_required);
        let mut total = 0.0;
        let mut min_prices = Vec::new();

        for option in data.bundle_options() {
            let prices = self.bundle_option_products_prices(option, min_price);

            if prices.is_empty() {
                continue;
            }

            let selection_min_price = min_or_zero(&prices);

            if option.option.is_required {
                total += selection_min_price;
            } else if !have_required_options {
                min_prices.push(selection_min_price);
            }
        }

        if !have_required_options && (min_price || !min_prices.is_empty()) {
            total = min_or_zero(&min_prices);
        }

        total
    }

    /// `Bundle::getMaximumPrice()` and `getRegularMaximumPrice()`: the dearest selection of every
    /// option, every product of a multiselect or checkbox option.
    fn bundle_maximum_price(&self, data: &ProductData, min_price: bool) -> f64 {
        let mut total = 0.0;

        for option in data.bundle_options() {
            let mut option_prices: Vec<f64> = Vec::new();

            for (link, product) in &option.products {
                if !is_saleable(product) {
                    continue;
                }

                let price = f64::from(link.qty)
                    * if min_price {
                        self.minimal_price(product, None)
                    } else {
                        product.price()
                    };

                if matches!(option.option.r#type.as_str(), "multiselect" | "checkbox") {
                    match option_prices.first_mut() {
                        Some(sum) => *sum += price,
                        None => option_prices.push(price),
                    }
                } else {
                    option_prices.push(price);
                }
            }

            if !option_prices.is_empty() {
                total += max_or_zero(&option_prices);
            }
        }

        total
    }
}

/// The variants a configurable product takes its price from: those for sale, or every one when it is
/// sold out, since a sold out product still has a price and never costs nothing.
fn priced_variants(data: &ProductData) -> Vec<&ProductData> {
    let saleable: Vec<_> = data.variants().iter().filter(|variant| is_saleable(variant)).collect();

    if saleable.is_empty() {
        data.variants().iter().collect()
    } else {
        saleable
    }
}

fn min_or_zero(prices: &[f64]) -> f64 {
    prices.iter().copied().reduce(f64::min).unwrap_or(0.0)
}

fn max_or_zero(prices: &[f64]) -> f64 {
    prices.iter().copied().reduce(f64::max).unwrap_or(0.0)
}

/// The current channel's id and the current customer group's id, which `AbstractType` reads its
/// prices for.
pub async fn current_pricing() -> laravel::Result<(u32, u32)> {
    let core = core::load().await?;
    let channel_id = core
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;
    let group_id = crate::customer::current_group().await?.id;

    Ok((channel_id, group_id))
}

/// `AbstractType::getPriceIndex()`: the product's price index in the current channel for the
/// current customer group.
pub fn price_index(
    data: &ProductData,
    channel_id: u32,
    group_id: u32,
) -> Option<&crate::models::product::ProductPriceIndex> {
    data.price_indices
        .iter()
        .find(|index| index.channel_id == channel_id && index.customer_group_id == Some(group_id))
}

/// `AbstractType::getMinimalPrice()` of loaded product data: the indexed minimal price, else the
/// `price` attribute.
pub fn minimal_price_of(data: &ProductData, channel_id: u32, group_id: u32) -> f64 {
    match price_index(data, channel_id, group_id) {
        Some(index) => index.min_price.to_f64().unwrap_or_default(),
        None => data.price(),
    }
}

/// `AbstractType::getFinalPrice($qty)`: the minimal price, or the indexer's price for the
/// quantity tier reached.
pub fn final_price_of(data: &ProductData, qty: Option<i32>, channel_id: u32, group_id: u32) -> f64 {
    if data.product.r#type == "bundle" {
        return 0.0;
    }

    match qty {
        None | Some(1) => minimal_price_of(data, channel_id, group_id),
        Some(qty) => PriceIndexer::new(channel_id, group_id).minimal_price(data, Some(qty)),
    }
}

/// `$product->getTypeInstance()->getMinimalPrice()`: the lowest price the product sells at to the
/// current customer group, from its price index, else its `price` attribute.
pub async fn minimal_price(product: &Product) -> laravel::Result<f64> {
    let (channel_id, group_id) = current_pricing().await?;
    let data = Loader::new().load_flat(product).await?;

    Ok(minimal_price_of(&data, channel_id, group_id))
}

/// `AbstractType::getCustomerGroupPrice($product, $qty)`: the price of the product for the current
/// customer group at the quantity tier reached, a group's own price winning over the price for
/// every group at the same tier.
pub fn customer_group_price_of(data: &ProductData, qty: i32, group_id: u32) -> f64 {
    let price = data.price();
    let prices: Vec<_> = data
        .customer_group_prices
        .iter()
        .filter(|group_price| {
            group_price.customer_group_id == Some(group_id) || group_price.customer_group_id.is_none()
        })
        .collect();

    if prices.is_empty() {
        return price;
    }

    let mut last_qty = 1;
    let mut last_price = price;
    let mut last_customer_group_id: Option<u32> = None;

    for group_price in prices {
        if qty < group_price.qty || group_price.qty < last_qty {
            continue;
        }

        if group_price.qty == last_qty
            && last_customer_group_id.is_some_and(|id| id != 0)
            && group_price.customer_group_id.is_none_or(|id| id == 0)
        {
            continue;
        }

        let value = group_price.value.to_f64().unwrap_or_default();

        if group_price.value_type == "discount" {
            if (0.0..=100.0).contains(&value) {
                last_price = price - (price * value) / 100.0;
                last_qty = group_price.qty;
                last_customer_group_id = group_price.customer_group_id;
            }
        } else if value >= 0.0 && value < last_price {
            last_price = value;
            last_qty = group_price.qty;
            last_customer_group_id = group_price.customer_group_id;
        }
    }

    last_price
}

/// `$product->getTypeInstance()->getCustomerGroupPricingOffers()`: the "buy n for x each and save
/// y%" lines of the product's quantity-based group prices for the current customer group.
pub async fn customer_group_pricing_offers(product: &Product) -> laravel::Result<Vec<String>> {
    let (_, group_id) = current_pricing().await?;
    let data = Loader::new().load_flat(product).await?;

    let mut group_prices: Vec<(i32, Decimal, String, Option<u32>)> = Vec::new();

    for group_price in data
        .customer_group_prices
        .iter()
        .filter(|group_price| {
            group_price.customer_group_id == Some(group_id) || group_price.customer_group_id.is_none()
        })
        .filter(|group_price| group_price.qty > 1)
        .map(|group_price| {
            (
                group_price.qty,
                group_price.value.clone(),
                group_price.value_type.clone(),
                group_price.customer_group_id,
            )
        })
    {
        if !group_prices.contains(&group_price) {
            group_prices.push(group_price);
        }
    }

    group_prices.sort_by_key(|group_price| group_price.0);

    let special_price = data.number("special_price");
    let mut lines = Vec::new();

    for (qty, value, _, _) in group_prices {
        if special_price.is_some_and(|special_price| value.to_f64().unwrap_or_default() >= special_price) {
            continue;
        }

        lines.push(offer_line(&data, qty, group_id).await?);
    }

    Ok(lines)
}

/// `$product->getTypeInstance()->getOfferLines((object) ['qty' => $qty])`: the line offering the
/// product's customer group price for `qty` items, with that price in the current currency
/// (escaped) and its discount on the product's price.
pub async fn offer_lines(product: &Product, qty: u32) -> laravel::Result<String> {
    let (_, group_id) = current_pricing().await?;
    let data = Loader::new().load_flat(product).await?;

    offer_line(&data, i32::try_from(qty).unwrap_or(i32::MAX), group_id).await
}

async fn offer_line(data: &ProductData, qty: i32, group_id: u32) -> laravel::Result<String> {
    let price = customer_group_price_of(data, qty, group_id);
    let product_price = data.price();

    let discount = php::number_format(
        if product_price > 0.0 {
            ((product_price - price) * 100.0) / product_price
        } else {
            0.0
        },
        2,
        ".",
        ",",
    );

    let formatted = core::load().await?.currency(price).await?;

    Ok(trans(
        "product::app.type.abstract.offers",
        &[
            ("qty", &qty.to_string()),
            ("price", &html_escape(&formatted)),
            ("discount", &format!("<span>{discount}%</span>")),
        ],
    ))
}

/// Blade's `e()`.
fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// `$skipAttributes` of the type named `product_type`: the attributes its products never edit.
pub fn skip_attributes(product_type: &str) -> &'static [&'static str] {
    match product_type {
        "virtual" => &[
            "length",
            "width",
            "height",
            "weight",
            "depth",
            "allow_rma",
            "rma_rule_id",
        ],
        "downloadable" | "booking" => &[
            "length",
            "width",
            "height",
            "weight",
            "depth",
            "manage_stock",
            "guest_checkout",
            "allow_rma",
            "rma_rule_id",
        ],
        "grouped" | "bundle" => &[
            "price",
            "cost",
            "special_price",
            "special_price_from",
            "special_price_to",
            "length",
            "width",
            "height",
            "weight",
            "depth",
            "manage_stock",
        ],
        "configurable" => &[
            "price",
            "cost",
            "special_price",
            "special_price_from",
            "special_price_to",
            "length",
            "width",
            "height",
            "weight",
            "manage_stock",
        ],
        _ => &[],
    }
}

/// Port of `AbstractType::getEditableAttributes()`: the family's attributes but the product's
/// super attributes and those its type skips.
pub async fn editable_attributes(product: &Product) -> laravel::Result<Vec<crate::models::attribute::Attribute>> {
    let super_attributes = super::configurable::super_attributes_of(product).await?;
    let skipped = skip_attributes(&product.r#type);

    Ok(
        crate::attribute::attributes::family_attributes(product.attribute_family_id)
            .await?
            .into_iter()
            .filter(|attribute| {
                !skipped.contains(&attribute.code.as_str())
                    && !super_attributes
                        .iter()
                        .any(|super_attribute| super_attribute.code == attribute.code)
            })
            .collect(),
    )
}
