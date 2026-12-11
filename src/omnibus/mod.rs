//! Bagisto's `Webkul\Omnibus` package: the price snapshots behind the EU Omnibus Directive's
//! "lowest price in the last 30 days".

mod console;
mod listeners;

use std::collections::{HashMap, HashSet};

use crate::support::views::composed as view;
use laravel::db::{self, col, values};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Map, Value, json};

use crate::models::omnibus::OmnibusPrice;
use crate::models::product::{Product, ProductGroupedProduct};
use crate::product::data::{Loader, ProductData};
use crate::product::type_instance::{decimal, round};
use crate::product::{prices, types};
use crate::support::core::{self, config};
use crate::support::php;

/// The system configuration field switching Omnibus on per channel.
const ENABLED_FIELD: &str = "catalog.products.omnibus.is_enabled";

/// Port of `Webkul\Omnibus\Services\OmnibusPriceManager`.
#[derive(Clone, Copy, Debug, Default)]
pub struct OmnibusPriceManager;

impl OmnibusPriceManager {
    /// Port of `OmnibusPriceManager::isEnabled`: the `catalog.products.omnibus.is_enabled`
    /// setting of the current channel, else the field's default.
    pub async fn is_enabled(&self) -> laravel::Result<bool> {
        Ok(config::is_truthy(&core::load().await?.config_data(ENABLED_FIELD)))
    }

    /// Port of `OmnibusPriceManager::recordPrice`: snapshots the price of the product and its
    /// descendants in every currency of every channel Omnibus is enabled on, and returns how many
    /// snapshots it wrote.
    pub async fn record_price(&self, product: &Product, recorded_at: Option<&str>) -> laravel::Result<u32> {
        self.record_bulk_price(std::slice::from_ref(product), recorded_at, None)
            .await
    }

    /// Port of `OmnibusPriceManager::recordBulkPrice`: snapshots a batch of products, skipping
    /// descendants already in the batch, calling `after_each_product` once per top-level product.
    pub async fn record_bulk_price(
        &self,
        products: &[Product],
        recorded_at: Option<&str>,
        mut after_each_product: Option<&mut (dyn FnMut() + Send)>,
    ) -> laravel::Result<u32> {
        if products.is_empty() {
            return Ok(0);
        }

        let mut snapshot_count = 0;
        let mut seen_ids: HashSet<u32> = products.iter().map(|product| product.id).collect();

        let mut current_batch = products.to_vec();
        let mut first_level = true;

        while !current_batch.is_empty() {
            let after_each = if first_level { after_each_product.take() } else { None };

            snapshot_count += dispatch_to_providers(&current_batch, recorded_at, after_each).await?;

            current_batch = collect_descendants(&current_batch, &seen_ids).await?;

            seen_ids.extend(current_batch.iter().map(|descendant| descendant.id));

            first_level = false;
        }

        Ok(snapshot_count)
    }

    /// Port of `OmnibusPriceManager::getLowestPrice`: the lowest snapshot of the product (or of
    /// its descendants) in the lookback window, `None` when Omnibus is disabled.
    pub async fn get_lowest_price(&self, product: &Product) -> laravel::Result<Option<f64>> {
        if !self.is_enabled().await? {
            return Ok(None);
        }

        resolve_provider(product).lowest_price(product).await
    }

    /// Port of `OmnibusPriceManager::getLowestPriceFormatted`.
    pub async fn get_lowest_price_formatted(&self, product: &Product) -> laravel::Result<Option<String>> {
        if !self.is_enabled().await? {
            return Ok(None);
        }

        resolve_provider(product).lowest_price_formatted(product).await
    }

    /// Port of `OmnibusPriceManager::getOmnibusPriceHtml`: the lowest price notice shown beside a
    /// discounted price, empty when Omnibus is disabled or nothing is discounted.
    pub async fn get_omnibus_price_html(&self, product: &Product) -> laravel::Result<String> {
        if !self.is_enabled().await? {
            return Ok(String::new());
        }

        resolve_provider(product).omnibus_price_html(product).await
    }

    /// Port of `OmnibusPriceManager::cleanOldRecords`: drops the snapshots older than
    /// `omnibus.snapshots.retention_days`.
    pub async fn clean_old_records(&self) -> laravel::Result<()> {
        let cutoff = days_ago(snapshot_days("retention_days"));

        OmnibusPrice::query()
            .filter(OmnibusPrice::recorded_at.lt(cutoff))
            .delete()
            .await?;

        Ok(())
    }

    /// Port of `OmnibusPriceManager::cleanAllRecords`.
    pub async fn clean_all_records(&self) -> laravel::Result<()> {
        OmnibusPrice::query().delete().await?;

        Ok(())
    }
}

/// Port of `OmnibusPriceManager::dispatchToProviders`: each type's products recorded by the type's
/// provider, the types in the order they first appear.
async fn dispatch_to_providers(
    products: &[Product],
    recorded_at: Option<&str>,
    mut after_each: Option<&mut (dyn FnMut() + Send)>,
) -> laravel::Result<u32> {
    let mut by_type: Vec<(&str, Vec<&Product>)> = Vec::new();

    for product in products {
        match by_type.iter_mut().find(|(r#type, _)| *r#type == product.r#type) {
            Some((_, batch)) => batch.push(product),
            None => by_type.push((product.r#type.as_str(), vec![product])),
        }
    }

    let mut snapshot_count = 0;

    for (_, type_batch) in by_type {
        let provider = resolve_provider(type_batch[0]);

        snapshot_count += provider
            .record_bulk_price(
                &type_batch,
                recorded_at,
                after_each
                    .as_mut()
                    .map(|after_each| &mut **after_each as &mut (dyn FnMut() + Send)),
            )
            .await?;
    }

    Ok(snapshot_count)
}

/// Port of `OmnibusPriceManager::collectDescendants`: the products making up the batch's prices
/// that were not recorded yet.
async fn collect_descendants(products: &[Product], seen_ids: &HashSet<u32>) -> laravel::Result<Vec<Product>> {
    let mut children_ids: Vec<u32> = Vec::new();

    for product in products {
        let provider = resolve_provider(product);

        for id in provider.descendant_product_ids(product).await? {
            if seen_ids.contains(&id) || children_ids.contains(&id) {
                continue;
            }

            children_ids.push(id);
        }
    }

    if children_ids.is_empty() {
        return Ok(Vec::new());
    }

    Product::query()
        .filter(Product::id.is_in(children_ids))
        .order_by(Product::id)
        .get()
        .await
}

/// Port of `Webkul\Omnibus\PriceProviders`: how each product type records and reads its prices.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OmnibusPriceProvider {
    /// `DefaultOmnibusPriceProvider`, for leaf product types.
    Default,
    /// `ConfigurableOmnibusPriceProvider`.
    Configurable,
    /// `GroupedOmnibusPriceProvider`.
    Grouped,
    /// `BundleOmnibusPriceProvider`.
    Bundle,
}

/// A snapshot row waiting to be inserted.
struct SnapshotRow {
    product_id: u32,
    channel_id: u32,
    currency_code: String,
    price: Decimal,
}

impl OmnibusPriceProvider {
    /// `DefaultOmnibusPriceProvider::INSERT_CHUNK_SIZE`.
    const INSERT_CHUNK_SIZE: usize = 500;

    /// Port of `OmnibusPriceProvider::getDescendantProductIds`: the products whose prices make up
    /// the product's.
    pub async fn descendant_product_ids(&self, product: &Product) -> laravel::Result<Vec<u32>> {
        match self {
            Self::Default => Ok(Vec::new()),
            // `ConfigurableOmnibusPriceProvider`: `$product->variants()->pluck('id')`.
            Self::Configurable => Ok(Product::query()
                .filter(Product::parent_id.eq(product.id))
                .order_by(Product::id)
                .get()
                .await?
                .into_iter()
                .map(|variant| variant.id)
                .collect()),
            // `GroupedOmnibusPriceProvider`: the unique associated product ids.
            Self::Grouped => {
                let mut ids: Vec<u32> = Vec::new();

                for link in grouped_products(product).await? {
                    if !ids.contains(&link.associated_product_id) {
                        ids.push(link.associated_product_id);
                    }
                }

                Ok(ids)
            }
            // `BundleOmnibusPriceProvider`: the unique products of the bundle's options.
            Self::Bundle => {
                let option_product_ids: Vec<u32> = db::table("product_bundle_option_products")
                    .join(
                        "product_bundle_options",
                        col("product_bundle_option_products.product_bundle_option_id")
                            .eq(col("product_bundle_options.id")),
                    )
                    .filter(col("product_bundle_options.product_id").eq(product.id))
                    .pluck("product_bundle_option_products.product_id")
                    .await?;

                let mut ids: Vec<u32> = Vec::new();

                for id in option_product_ids {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }

                Ok(ids)
            }
        }
    }

    /// Port of `DefaultOmnibusPriceProvider::recordBulkPrice` (which every provider inherits):
    /// the products' minimal prices in every currency of every channel Omnibus is enabled on,
    /// skipping missing and unchanged prices, the current channel and currency restored after.
    async fn record_bulk_price(
        &self,
        products: &[&Product],
        recorded_at: Option<&str>,
        mut after_each: Option<&mut (dyn FnMut() + Send)>,
    ) -> laravel::Result<u32> {
        if products.is_empty() {
            return Ok(0);
        }

        let recorded_at = match recorded_at {
            Some(recorded_at) => php::parse_date(recorded_at)
                .map(|date| date.timestamp())
                .ok_or_else(|| laravel::Error::msg(format!("Could not parse the date `{recorded_at}`.")))?,
            None => now_in_seconds(),
        };

        let product_ids: Vec<u32> = products.iter().map(|product| product.id).collect();
        let mut latest_price_map = fetch_latest_price_map(&product_ids).await?;

        let core = core::load().await?;

        let enabled_channels: Vec<_> = core
            .all_channels()
            .iter()
            .filter(|channel| config::is_truthy(&core.config_data_in(ENABLED_FIELD, Some(&channel.code), None)))
            .cloned()
            .collect();

        let original_channel_id = core.current_channel().map(|channel| channel.id);
        let original_currency_code = core.current_currency().map(|currency| currency.code.clone());

        let mut rows: Vec<SnapshotRow> = Vec::new();

        let recorded: laravel::Result<()> = async {
            let group_id = crate::customer::current_group().await?.id;
            let mut loader = Loader::new();

            for product in products {
                let data = loader.load(product).await?;

                for channel in &enabled_channels {
                    core.set_current_channel(channel.id);

                    let currency_codes: Vec<String> = core
                        .channel_currencies(channel)
                        .into_iter()
                        .map(|currency| currency.code.clone())
                        .collect();

                    for currency_code in currency_codes {
                        core.set_current_currency(&currency_code);

                        // `$product->getTypeInstance()->getMinimalPrice()`.
                        let price = types::minimal_price_of(&data, channel.id, group_id);

                        if price == 0.0 {
                            continue;
                        }

                        let key = format!("{}:{}:{}", product.id, channel.id, currency_code);

                        if let Some(latest_price) = latest_price_map.get(&key)
                            && round(*latest_price, 4) == round(price, 4)
                        {
                            continue;
                        }

                        rows.push(SnapshotRow {
                            product_id: product.id,
                            channel_id: channel.id,
                            currency_code,
                            price: decimal(price),
                        });

                        latest_price_map.insert(key, price);
                    }
                }

                if let Some(after_each) = after_each.as_deref_mut() {
                    after_each();
                }
            }

            Ok(())
        }
        .await;

        if let Some(channel_id) = original_channel_id {
            core.set_current_channel(channel_id);
        }

        if let Some(currency_code) = &original_currency_code {
            core.set_current_currency(currency_code);
        }

        recorded?;

        let now = now_in_seconds();

        for chunk in rows.chunks(Self::INSERT_CHUNK_SIZE) {
            let values: Vec<_> = chunk
                .iter()
                .map(|row| {
                    values! {
                        product_id: row.product_id,
                        channel_id: row.channel_id,
                        currency_code: row.currency_code.as_str(),
                        price: row.price.clone(),
                        recorded_at: recorded_at,
                        created_at: now,
                        updated_at: now,
                    }
                })
                .collect();

            db::table("product_omnibus_prices").insert(values).await?;
        }

        Ok(u32::try_from(rows.len()).unwrap_or(u32::MAX))
    }

    /// Port of `DefaultOmnibusPriceProvider::getLowestPrice`: the lowest snapshot of the product
    /// and its descendants in the current channel and currency, from the lookback window up to
    /// the start of the product's special price (now when it has none).
    async fn lowest_price(&self, product: &Product) -> laravel::Result<Option<f64>> {
        let core = core::load().await?;

        let channel_id = core
            .current_channel()
            .map(|channel| channel.id)
            .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;
        let currency_code = core
            .current_currency()
            .map(|currency| currency.code.clone())
            .unwrap_or_default();

        let special_price_from = product.attribute_value("special_price_from").await?;

        let promo_start_date = if config::is_truthy(&special_price_from) {
            php::parse_date(&config::display(&special_price_from)).map(|date| date.timestamp())
        } else {
            // Snapshots hold whole seconds, so one recorded earlier in this second is before
            // `now()` too; PHP's `recorded_at < now()` only finds it a second later.
            now_in_seconds().checked_add(1.second()).ok()
        };

        let mut product_ids = vec![product.id];
        product_ids.extend(self.descendant_product_ids(product).await?);

        lowest_snapshot_price(&product_ids, channel_id, &currency_code, promo_start_date).await
    }

    /// Port of `DefaultOmnibusPriceProvider::getLowestPriceFormatted`.
    async fn lowest_price_formatted(&self, product: &Product) -> laravel::Result<Option<String>> {
        let Some(price) = self.lowest_price(product).await? else {
            return Ok(None);
        };

        Ok(Some(format_in_current_currency(price).await?))
    }

    /// Port of `getOmnibusPriceHtml` of the provider: `Default` and `Bundle` show the product's
    /// own lowest price, `Configurable` adds each variant's, and `Grouped` lists the discounted
    /// associated products.
    async fn omnibus_price_html(&self, product: &Product) -> laravel::Result<String> {
        if !have_discount(product).await? {
            return Ok(String::new());
        }

        match self {
            Self::Default | Self::Bundle => {
                let Some(lowest_price) = self.lowest_price(product).await?.filter(|price| *price > 0.0) else {
                    return Ok(String::new());
                };

                let formatted_price = format_in_current_currency(lowest_price).await?;

                render(
                    "shop.products.omnibus.default",
                    json!({ "formattedPrice": formatted_price }),
                )
            }
            Self::Configurable => {
                // No snapshot history yet: a configurable parent has no price of its own to fall
                // back to.
                let Some(lowest_price) = self.lowest_price(product).await?.filter(|price| *price > 0.0) else {
                    return Ok(String::new());
                };

                let formatted_price = format_in_current_currency(lowest_price).await?;

                let variants = Product::query()
                    .filter(Product::parent_id.eq(product.id))
                    .order_by(Product::id)
                    .get()
                    .await?;

                let mut variant_prices = Map::new();

                for variant in &variants {
                    if let Some(formatted_variant_price) = self
                        .lowest_price_formatted(variant)
                        .await?
                        .filter(|price| !price.is_empty())
                    {
                        variant_prices.insert(variant.id.to_string(), Value::String(formatted_variant_price));
                    }
                }

                // PHP encodes an empty array as `[]`.
                let variant_prices = if variant_prices.is_empty() {
                    json!([])
                } else {
                    Value::Object(variant_prices)
                };

                render(
                    "shop.products.omnibus.configurable",
                    json!({
                        "formattedPrice": formatted_price,
                        "variantPrices": variant_prices,
                    }),
                )
            }
            Self::Grouped => {
                let mut items = Vec::new();

                for grouped_product in grouped_products(product).await? {
                    let Some(associated) = Product::find(grouped_product.associated_product_id).await? else {
                        continue;
                    };

                    if !have_discount(&associated).await? {
                        continue;
                    }

                    let Some(formatted_price) = self
                        .lowest_price_formatted(&associated)
                        .await?
                        .filter(|price| !price.is_empty())
                    else {
                        continue;
                    };

                    items.push(json!({
                        "name": associated.attribute_value("name").await?,
                        "price": formatted_price,
                    }));
                }

                if items.is_empty() {
                    return Ok(String::new());
                }

                render("shop.products.omnibus.grouped", json!({ "items": items }))
            }
        }
    }
}

/// Port of `Webkul\Omnibus\Services\OmnibusPriceProviderResolver::resolve`: the provider of the
/// product's type, as `omnibus.providers` maps it.
pub fn resolve_provider(product: &Product) -> OmnibusPriceProvider {
    let class = config::get(&format!("omnibus.providers.types.{}", product.r#type))
        .filter(|class| !class.is_null())
        .or_else(|| config::get("omnibus.providers.default"))
        .and_then(Value::as_str)
        .unwrap_or("Webkul\\Omnibus\\PriceProviders\\DefaultOmnibusPriceProvider");

    match class.rsplit('\\').next().unwrap_or_default() {
        "ConfigurableOmnibusPriceProvider" => OmnibusPriceProvider::Configurable,
        "GroupedOmnibusPriceProvider" => OmnibusPriceProvider::Grouped,
        "BundleOmnibusPriceProvider" => OmnibusPriceProvider::Bundle,
        _ => OmnibusPriceProvider::Default,
    }
}

/// `$product->grouped_products`.
async fn grouped_products(product: &Product) -> laravel::Result<Vec<ProductGroupedProduct>> {
    ProductGroupedProduct::query()
        .filter(ProductGroupedProduct::product_id.eq(product.id))
        .order_by(ProductGroupedProduct::id)
        .get()
        .await
}

/// `$product->getTypeInstance()->haveDiscount()`.
async fn have_discount(product: &Product) -> laravel::Result<bool> {
    let data: ProductData = Loader::new().load(product).await?;

    prices::have_discount(&data).await
}

/// `core()->formatPrice($price, core()->getCurrentCurrencyCode())`.
async fn format_in_current_currency(price: f64) -> laravel::Result<String> {
    let core = core::load().await?;

    let currency_code = core.current_currency().map(|currency| currency.code.clone());

    Ok(core.format_price(Some(price), currency_code.as_deref()))
}

/// `view($template, $data)->render()`.
fn render(template: &str, data: Value) -> laravel::Result<String> {
    Ok(view(template, data).render()?.as_str().to_owned())
}

/// Port of `DefaultOmnibusPriceProvider::fetchLatestPriceMap`: the price of the latest snapshot of
/// each product, channel and currency, keyed `product:channel:currency`.
async fn fetch_latest_price_map(product_ids: &[u32]) -> laravel::Result<HashMap<String, f64>> {
    if product_ids.is_empty() {
        return Ok(HashMap::new());
    }

    let snapshots = OmnibusPrice::query()
        .filter(OmnibusPrice::product_id.is_in(product_ids.to_vec()))
        .order_by(OmnibusPrice::recorded_at)
        .order_by(OmnibusPrice::id)
        .get()
        .await?;

    let mut latest: HashMap<String, (Timestamp, f64)> = HashMap::new();

    for snapshot in snapshots {
        let key = format!(
            "{}:{}:{}",
            snapshot.product_id, snapshot.channel_id, snapshot.currency_code
        );

        let price = snapshot.price.to_f64().unwrap_or_default();

        match latest.get(&key) {
            Some((recorded_at, _)) if *recorded_at > snapshot.recorded_at => {}
            _ => {
                latest.insert(key, (snapshot.recorded_at, price));
            }
        }
    }

    Ok(latest.into_iter().map(|(key, (_, price))| (key, price)).collect())
}

/// Port of `Webkul\Omnibus\Repositories\OmnibusPriceRepository::getLowestPrice`: the lowest
/// snapshot price of the products recorded since the lookback window opened and before the
/// promotion started.
async fn lowest_snapshot_price(
    product_ids: &[u32],
    channel_id: u32,
    currency_code: &str,
    promo_start_date: Option<Timestamp>,
) -> laravel::Result<Option<f64>> {
    let start_date = days_ago(snapshot_days("lookback_days"));

    let mut query = OmnibusPrice::query()
        .filter(OmnibusPrice::product_id.is_in(product_ids.to_vec()))
        .filter(OmnibusPrice::channel_id.eq(channel_id))
        .filter(OmnibusPrice::currency_code.eq(currency_code))
        .filter(OmnibusPrice::recorded_at.ge(start_date));

    if let Some(promo_start_date) = promo_start_date {
        query = query.filter(OmnibusPrice::recorded_at.lt(promo_start_date));
    }

    let min_price: Option<Decimal> = query.min(OmnibusPrice::price).await?;

    Ok(min_price.map(|price| price.to_f64().unwrap_or_default()))
}

/// `config('omnibus.snapshots.{$key}')`.
fn snapshot_days(key: &str) -> i64 {
    config::get(&format!("omnibus.snapshots.{key}"))
        .and_then(|days| {
            days.as_i64()
                .or_else(|| days.as_str().and_then(|days| days.trim().parse().ok()))
        })
        .unwrap_or_default()
}

/// `now()->subDays($days)`, to the second as `toDateTimeString()` writes it.
fn days_ago(days: i64) -> Timestamp {
    now_in_seconds()
        .checked_sub((days * 24).hours())
        .unwrap_or(Timestamp::MIN)
}

/// `now()` to the second, as Carbon's `toDateTimeString()` writes it into a query or a row: the
/// database would round the fraction of a second, and a price recorded within the second a page asks for
/// the prices before `now` would land after it.
fn now_in_seconds() -> Timestamp {
    Timestamp::from_second(laravel::now().timestamp().as_second()).unwrap_or(Timestamp::MIN)
}
