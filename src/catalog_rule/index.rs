//! Port of `packages/Webkul/CatalogRule/src/Helpers`: `CatalogRuleIndex`, `CatalogRuleProduct` and
//! `CatalogRuleProductPrice`, which index the products a catalog rule matches
//! (`catalog_rule_products`) and the prices it gives them on yesterday, today and tomorrow
//! (`catalog_rule_product_prices`).

use std::collections::HashMap;

use laravel::db::{self, Values, col};
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, civil};

use crate::models::catalog_rule::{CatalogRule, CatalogRuleProduct};
use crate::models::product::{Product, ProductBundleOption, ProductBundleOptionProduct, ProductGroupedProduct};
use crate::product::types;
use crate::rule::validator::{RuleConditions, RuleEntity, Validator};
use crate::support::{core, php};

/// The batch size the indexers write `catalog_rule_products` and their prices in.
const BATCH_COUNT: usize = 1000;

impl RuleConditions for CatalogRule {
    fn conditions(&self) -> Option<&serde_json::Value> {
        self.conditions.as_ref()
    }

    fn condition_type(&self) -> i8 {
        self.condition_type
    }
}

/// Port of `CatalogRuleIndex::reIndexComplete`: every active rule's products and prices.
pub async fn reindex_complete() -> laravel::Result<()> {
    clean_product_indices(&[]).await?;

    for rule in catalog_rules().await? {
        insert_rule_product(&rule, None).await?;
    }

    index_rule_product_price(None).await
}

/// Port of `CatalogRuleIndex::reIndexRule`: the rule's products, when it runs today, and every
/// rule price.
pub async fn reindex_rule(rule: &CatalogRule) -> laravel::Result<()> {
    clean_rule_indices(rule).await?;

    let now = laravel::now().timestamp();
    let (starts_from, ends_till) = rule_bounds(rule)?;

    if starts_from.is_none_or(|starts_from| starts_from <= now) && ends_till.is_none_or(|ends_till| ends_till >= now) {
        insert_rule_product(rule, None).await?;
    }

    index_rule_product_price(None).await
}

/// Port of `CatalogRuleIndex::reIndexProduct`: the product's (or its children's) rule products and
/// prices under every active rule.
pub async fn reindex_product(product: &Product) -> laravel::Result<()> {
    if !types::price_rule_can_be_applied(&product.r#type) {
        return Ok(());
    }

    let product_ids = if types::is_composite(&product.r#type) {
        children_ids(product).await?
    } else {
        vec![product.id]
    };

    clean_product_indices(&product_ids).await?;

    for rule in catalog_rules().await? {
        insert_rule_product(&rule, Some(product)).await?;
    }

    index_rule_product_price(Some(product)).await
}

/// Port of `CatalogRuleIndex::cleanRuleIndices`: the rule's products, and every rule price.
pub async fn clean_rule_indices(rule: &CatalogRule) -> laravel::Result<()> {
    db::table("catalog_rule_products")
        .filter(col("catalog_rule_id").eq(rule.id))
        .delete()
        .await?;

    clean_product_price_indices(&[]).await
}

/// Port of `CatalogRuleIndex::cleanProductIndices`: the rule products and prices of the products,
/// of every product when none are given.
pub async fn clean_product_indices(product_ids: &[u32]) -> laravel::Result<()> {
    if product_ids.is_empty() {
        db::table("catalog_rule_products").delete().await?;
    } else {
        db::table("catalog_rule_products")
            .filter(col("product_id").is_in(product_ids))
            .delete()
            .await?;
    }

    clean_product_price_indices(product_ids).await
}

/// Port of `CatalogRuleProductPrice::cleanProductPriceIndices`.
async fn clean_product_price_indices(product_ids: &[u32]) -> laravel::Result<()> {
    if product_ids.is_empty() {
        db::table("catalog_rule_product_prices").delete().await?;
    } else {
        db::table("catalog_rule_product_prices")
            .filter(col("product_id").is_in(product_ids))
            .delete()
            .await?;
    }

    Ok(())
}

/// Port of `CatalogRuleIndex::getCatalogRules`: the active rules running today, by sort order.
async fn catalog_rules() -> laravel::Result<Vec<CatalogRule>> {
    let today = types::today();

    CatalogRule::query()
        .filter(CatalogRule::status.eq(true))
        .filter(CatalogRule::starts_from.le(today) | CatalogRule::starts_from.is_null())
        .filter(CatalogRule::ends_till.ge(today) | CatalogRule::ends_till.is_null())
        .order_by(CatalogRule::sort_order)
        .order_by(CatalogRule::id)
        .get()
        .await
}

/// The rule's `starts_from` at `00:00:01` and `ends_till` at `23:59:59`, in the application
/// timezone.
fn rule_bounds(rule: &CatalogRule) -> laravel::Result<(Option<Timestamp>, Option<Timestamp>)> {
    let at = |date: Option<civil::Date>, hour, minute, second| -> laravel::Result<Option<Timestamp>> {
        date.map(|date| Ok(date.at(hour, minute, second, 0).in_tz(&php::timezone())?.timestamp()))
            .transpose()
    };

    Ok((at(rule.starts_from, 0, 0, 1)?, at(rule.ends_till, 23, 59, 59)?))
}

/// `$product->getTypeInstance()->getChildrenIds()`.
async fn children_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let ids: Vec<u32> = match product.r#type.as_str() {
        "configurable" => Product::query()
            .filter(Product::parent_id.eq(product.id))
            .order_by(Product::id)
            .get()
            .await?
            .into_iter()
            .map(|variant| variant.id)
            .collect(),
        "grouped" => ProductGroupedProduct::query()
            .filter(ProductGroupedProduct::product_id.eq(product.id))
            .order_by(ProductGroupedProduct::id)
            .get()
            .await?
            .into_iter()
            .map(|grouped| grouped.associated_product_id)
            .collect(),
        "bundle" => {
            let option_ids = ProductBundleOption::query()
                .filter(ProductBundleOption::product_id.eq(product.id))
                .get()
                .await?
                .into_iter()
                .map(|option| option.id)
                .collect::<Vec<_>>();

            ProductBundleOptionProduct::query()
                .filter(ProductBundleOptionProduct::product_bundle_option_id.is_in(option_ids))
                .order_by(ProductBundleOptionProduct::id)
                .get()
                .await?
                .into_iter()
                .map(|option_product| option_product.product_id)
                .collect()
        }
        _ => Vec::new(),
    };

    let mut unique = Vec::with_capacity(ids.len());
    for id in ids {
        if !unique.contains(&id) {
            unique.push(id);
        }
    }

    Ok(unique)
}

/// Port of `CatalogRuleProduct::insertRuleProduct`: a row for each product the rule matches on
/// each of its channels for each of its customer groups.
async fn insert_rule_product(rule: &CatalogRule, product: Option<&Product>) -> laravel::Result<()> {
    if rule.discount_amount.to_f64().unwrap_or_default() == 0.0 {
        return Ok(());
    }

    let product_ids = matching_product_ids(rule, product).await?;
    let (starts_from, ends_till) = rule_bounds(rule)?;

    let channel_ids: Vec<u32> = db::table("catalog_rule_channels")
        .filter(col("catalog_rule_id").eq(rule.id))
        .order_by("channel_id")
        .pluck("channel_id")
        .await?;
    let customer_group_ids: Vec<u32> = db::table("catalog_rule_customer_groups")
        .filter(col("catalog_rule_id").eq(rule.id))
        .order_by("customer_group_id")
        .pluck("customer_group_id")
        .await?;

    let mut rows = Vec::new();

    for product_id in &product_ids {
        for channel_id in &channel_ids {
            for customer_group_id in &customer_group_ids {
                rows.push(
                    Values::new()
                        .set("starts_from", starts_from)
                        .set("ends_till", ends_till)
                        .set("catalog_rule_id", rule.id)
                        .set("channel_id", *channel_id)
                        .set("customer_group_id", *customer_group_id)
                        .set("product_id", *product_id)
                        .set("discount_amount", rule.discount_amount.clone())
                        .set("action_type", rule.action_type.clone())
                        .set("end_other_rules", rule.end_other_rules)
                        .set("sort_order", rule.sort_order),
                );

                if rows.len() == BATCH_COUNT {
                    db::table("catalog_rule_products")
                        .insert(std::mem::take(&mut rows))
                        .await?;
                }
            }
        }
    }

    if !rows.is_empty() {
        db::table("catalog_rule_products").insert(rows).await?;
    }

    Ok(())
}

/// Port of `CatalogRuleProduct::getMatchingProductIds`: the products (the given one and its
/// variants, when given) the rule's conditions hold for, leaving out composite products and the
/// types no price rule applies to.
async fn matching_product_ids(rule: &CatalogRule, product: Option<&Product>) -> laravel::Result<Vec<u32>> {
    let mut query = Product::query().order_by(Product::id);

    if let Some(product) = product {
        query = query.filter(Product::id.eq(product.id) | Product::parent_id.eq(product.id));
    }

    let mut product_ids = Vec::new();

    for candidate in query.get().await? {
        if !types::price_rule_can_be_applied(&candidate.r#type) || types::is_composite(&candidate.r#type) {
            continue;
        }

        if Validator.validate(rule, RuleEntity::Product(&candidate)).await? {
            product_ids.push(candidate.id);
        }
    }

    Ok(product_ids)
}

/// A `catalog_rule_products` row with the product's price, as `getCatalogRuleProducts` selects it.
struct RuleProductRow {
    row: CatalogRuleProduct,
    price: Option<f64>,
}

/// Port of `CatalogRuleProduct::getCatalogRuleProducts`: the rule product rows (of the product, or
/// its children for a composite product) with the product's price, ordered by channel, customer
/// group, product, sort order and rule.
async fn catalog_rule_products(product: Option<&Product>) -> laravel::Result<Vec<RuleProductRow>> {
    let mut query = CatalogRuleProduct::query()
        .order_by(CatalogRuleProduct::channel_id)
        .order_by(CatalogRuleProduct::customer_group_id)
        .order_by(CatalogRuleProduct::product_id)
        .order_by(CatalogRuleProduct::sort_order)
        .order_by(CatalogRuleProduct::catalog_rule_id);

    if let Some(product) = product
        && types::price_rule_can_be_applied(&product.r#type)
    {
        query = if types::is_composite(&product.r#type) {
            query.filter(CatalogRuleProduct::product_id.is_in(children_ids(product).await?))
        } else {
            query.filter(CatalogRuleProduct::product_id.eq(product.id))
        };
    }

    let rows = query.get().await?;
    let prices = product_prices(&rows).await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let price = prices.get(&row.product_id).copied().flatten();
            RuleProductRow { row, price }
        })
        .collect())
}

/// `addAttributeToSelect('price', $query)`: each product's stored price, read in the default
/// channel and the admin locale when the price attribute varies by them.
async fn product_prices(rows: &[CatalogRuleProduct]) -> laravel::Result<HashMap<u32, Option<f64>>> {
    let Some(attribute) = crate::attribute::attributes::find_by_code("price").await? else {
        return Ok(HashMap::new());
    };

    let core = core::load().await?;
    let product_ids: Vec<u32> = rows.iter().map(|row| row.product_id).collect();

    let mut query = db::table("product_attribute_values")
        .filter(col("attribute_id").eq(attribute.id))
        .filter(col("product_id").is_in(&product_ids));

    query = if attribute.value_per_channel {
        query.filter(col("channel").eq(core.default_channel_code().unwrap_or_default()))
    } else {
        query.filter(col("channel").is_null())
    };
    query = if attribute.value_per_locale {
        query.filter(col("locale").eq(crate::support::translator::locale()))
    } else {
        query.filter(col("locale").is_null())
    };

    let values: Vec<(u32, Option<Decimal>)> = query
        .select(["product_id", attribute.column_name()])
        .order_by("id")
        .get()
        .await?;

    let mut prices = HashMap::new();
    for (product_id, price) in values {
        prices
            .entry(product_id)
            .or_insert_with(|| price.and_then(|price| price.to_f64()));
    }

    Ok(prices)
}

/// A `catalog_rule_product_prices` row being worked out.
struct PriceRow {
    rule_date: civil::Date,
    catalog_rule_id: u32,
    channel_id: u32,
    customer_group_id: u32,
    product_id: u32,
    price: f64,
    starts_from: Option<Timestamp>,
    ends_till: Option<Timestamp>,
}

/// Port of `CatalogRuleProductPrice::indexRuleProductPrice`: the price each product gets on
/// yesterday, today and tomorrow from the rules in force then, applied in sort order until one
/// ends the others.
async fn index_rule_product_price(product: Option<&Product>) -> laravel::Result<()> {
    let now = php::now();
    let timezone = php::timezone();
    let dates = [
        now.clone(),
        now.date().yesterday()?.at(23, 59, 59, 0).in_tz(&timezone)?,
        now.date().tomorrow()?.at(0, 0, 0, 0).in_tz(&timezone)?,
    ];

    let mut prices: Vec<PriceRow> = Vec::new();
    let mut price_keys: HashMap<(i64, u32, u32, u32), usize> = HashMap::new();
    let mut end_rule_flags: Vec<(i64, u32, u32, u32)> = Vec::new();
    let mut previous_key: Option<(u32, u32, u32)> = None;

    for RuleProductRow { row, price } in catalog_rule_products(product).await? {
        let product_key = (row.product_id, row.channel_id, row.customer_group_id);

        if previous_key.is_some_and(|previous_key| previous_key != product_key) {
            end_rule_flags.clear();

            if prices.len() > BATCH_COUNT {
                insert_prices(std::mem::take(&mut prices)).await?;
                price_keys.clear();
            }
        }

        for date in &dates {
            let instant = date.timestamp();

            if row.starts_from.is_some_and(|starts_from| instant < starts_from)
                || row.ends_till.is_some_and(|ends_till| instant > ends_till)
            {
                continue;
            }

            let price_key = (instant.as_second(), product_key.0, product_key.1, product_key.2);

            if end_rule_flags.contains(&price_key) {
                continue;
            }

            match price_keys.get(&price_key) {
                None => {
                    price_keys.insert(price_key, prices.len());
                    prices.push(PriceRow {
                        rule_date: date.date(),
                        catalog_rule_id: row.catalog_rule_id,
                        channel_id: row.channel_id,
                        customer_group_id: row.customer_group_id,
                        product_id: row.product_id,
                        price: calculate(&row, price.unwrap_or(0.0)),
                        starts_from: row.starts_from,
                        ends_till: row.ends_till,
                    });
                }
                Some(index) => {
                    let existing = &mut prices[*index];

                    existing.price = calculate(&row, existing.price);
                    existing.starts_from = existing.starts_from.max(row.starts_from);
                    existing.ends_till = match (existing.ends_till, row.ends_till) {
                        (Some(existing), Some(ends_till)) => Some(existing.min(ends_till)),
                        _ => None,
                    };
                }
            }

            if row.end_other_rules {
                end_rule_flags.push(price_key);
            }
        }

        previous_key = Some(product_key);
    }

    insert_prices(prices).await
}

/// Port of `CatalogRuleProductPrice::calculate`: the price after the rule's action.
fn calculate(rule: &CatalogRuleProduct, price: f64) -> f64 {
    let discount = rule.discount_amount.to_f64().unwrap_or_default();

    match rule.action_type.as_deref() {
        Some("to_fixed") => discount.min(price),
        Some("to_percent") => price * discount / 100.0,
        Some("by_fixed") => (price - discount).max(0.0),
        Some("by_percent") => price * (1.0 - discount / 100.0),
        _ => price,
    }
}

/// `$catalogRuleProductPriceRepository->insert($prices)`.
async fn insert_prices(prices: Vec<PriceRow>) -> laravel::Result<()> {
    if prices.is_empty() {
        return Ok(());
    }

    let rows: Vec<Values> = prices
        .into_iter()
        .map(|price| {
            Values::new()
                .set("rule_date", price.rule_date)
                .set("catalog_rule_id", price.catalog_rule_id)
                .set("channel_id", price.channel_id)
                .set("customer_group_id", price.customer_group_id)
                .set("product_id", price.product_id)
                .set("price", price.price)
                .set("starts_from", price.starts_from)
                .set("ends_till", price.ends_till)
        })
        .collect();

    db::table("catalog_rule_product_prices").insert(rows).await?;

    Ok(())
}
