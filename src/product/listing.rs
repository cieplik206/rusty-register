//! The product listing: `ProductRepository::getAll`, `searchFromDatabase` and
//! `searchFromExternalEngine`, and the engines' `getMaxPrice`
//! (`packages/Webkul/Product/src/Repositories/ProductRepository.php`,
//! `packages/Webkul/Product/src/Services/Search/Engines/DatabaseEngine.php`).

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, Condition, col};
use laravel::pagination;
use serde_json::{Map, Value};

use super::search::{ElasticSearchEngine, SearchContext, SearchEngine, SearchOptions};
use super::toolbar;
use crate::attribute::attributes;
use crate::marketing::search_synonyms::synonyms_by_query;
use crate::models::attribute::Attribute;
use crate::models::product::Product;
use crate::support::core::{self, config::display};
use crate::support::php;

/// The attributes `applyCoreAttributeFilters` handles.
const CORE_FILTER_CODES: [&str; 4] = ["name", "status", "visible_individually", "url_key"];

/// A page of the listing, as `LengthAwarePaginator` holds it.
#[derive(Clone, Debug)]
pub struct ProductPage {
    pub products: Vec<Product>,
    pub total: u64,
    pub per_page: u64,
    pub current_page: u64,
}

/// `$params[$key]` unless PHP's `empty()` holds for it.
pub(crate) fn filled(params: &Map<String, Value>, key: &str) -> Option<String> {
    match params.get(key) {
        None | Some(Value::Null) | Some(Value::Bool(false)) => None,
        Some(Value::Array(items)) if items.is_empty() => None,
        Some(Value::Object(items)) if items.is_empty() => None,
        Some(value) => {
            let text = display(value);
            (!text.is_empty() && text != "0").then_some(text)
        }
    }
}

/// `urldecode($value)`.
fn urldecode(value: &str) -> String {
    php::rawurldecode(&value.replace('+', " "))
}

/// `explode(',', $value)`.
fn explode(value: &str) -> Vec<String> {
    value.split(',').map(str::to_owned).collect()
}

/// `(float) $value`, as `core()->convertToBasePrice` reads its amount.
pub(crate) fn amount(value: &str) -> f64 {
    let trimmed = value.trim_start();
    let end = trimmed
        .char_indices()
        .take_while(|(index, character)| {
            character.is_ascii_digit() || *character == '.' || (*index == 0 && matches!(character, '-' | '+'))
        })
        .last()
        .map_or(0, |(index, character)| index + character.len_utf8());

    trimmed[..end].parse().unwrap_or(0.0)
}

/// Port of `SearchEngineManager::resolveDriver(SearchContextEnum::STOREFRONT)`.
pub(crate) async fn storefront_driver() -> laravel::Result<SearchEngine> {
    SearchEngine::resolve(SearchContext::Storefront).await
}

/// Port of `ProductRepository::getAll` in the storefront search context: the external engine's
/// page when the storefront searches with one, else the database's.
pub async fn get_all(params: Map<String, Value>) -> laravel::Result<ProductPage> {
    if storefront_driver().await? != SearchEngine::Database {
        return search_from_external_engine(params).await;
    }

    search_from_database(params).await
}

/// Port of `ProductRepository::searchFromExternalEngine`: the page of ids the engine finds, read
/// back from the catalog in the engine's order.
pub async fn search_from_external_engine(params: Map<String, Value>) -> laravel::Result<ProductPage> {
    let current_page = pagination::current_page();
    let limit = u64::from(toolbar::limit(&params).await?);
    let sort_options = toolbar::order(&params).await?;

    let indices = ElasticSearchEngine
        .search(
            &params,
            &SearchOptions {
                from: (current_page * limit).saturating_sub(limit),
                limit,
                sort: sort_options.sort.to_owned(),
                order: sort_options.order.to_owned(),
            },
        )
        .await?;

    // `whereIn('products.id', [])` matches nothing.
    let products = if indices.total == 0 || indices.ids.is_empty() {
        Vec::new()
    } else {
        let mut qb = db::table("products")
            .select(["products.id"])
            .filter(col("products.id").is_in(&indices.ids));

        if filled(&params, "type").as_deref() == Some("simple")
            && filled(&params, "exclude_customizable_products").is_some()
        {
            qb = qb
                .left_join(
                    "product_customizable_options",
                    col("products.id").eq(col("product_customizable_options.product_id")),
                )
                .filter(col("product_customizable_options.id").is_null());
        }

        let ids: Vec<u32> = qb.pluck("products.id").await?;
        let found = Product::query().filter(Product::id.is_in(&ids)).get().await?;

        // `orderByRaw(orderByField('products.id', $indices['ids']))`.
        indices
            .ids
            .iter()
            .filter_map(|id| found.iter().find(|product| product.id == *id).cloned())
            .collect()
    };

    Ok(ProductPage {
        products,
        total: indices.total,
        per_page: limit,
        current_page,
    })
}

/// Port of `ProductRepository::searchFromDatabase`: the active, visible products matching the
/// parameters, a page at a time.
pub async fn search_from_database(mut params: Map<String, Value>) -> laravel::Result<ProductPage> {
    params.entry("url_key").or_insert(Value::Null);

    if let Some(query) = filled(&params, "query") {
        params.insert(String::from("name"), Value::String(query));
    }

    let group = crate::customer::current_group().await?;

    let mut qb = db::table("products")
        .select(["products.id"])
        .left_join(
            "products as variants",
            db::raw!("COALESCE(variants.parent_id, variants.id) = products.id"),
        )
        .left_join(
            "product_price_indices",
            col("products.id").eq(col("product_price_indices.product_id"))
                & col("product_price_indices.customer_group_id").eq(group.id),
        );

    qb = apply_category_filter(qb, &params);
    qb = apply_channel_filter(qb, &params);
    qb = apply_type_filter(qb, &params);
    qb = apply_price_filter(qb, &params).await?;

    let codes: Vec<String> = params.keys().cloned().collect();
    let filterable = attributes::find_by_codes(&codes).await?;

    qb = apply_price_attribute_filters(qb, &params, &filterable).await?;
    qb = apply_core_attribute_filters(qb, &params, &filterable).await?;
    qb = apply_custom_attribute_filters(qb, &params, &filterable)?;
    let total = db::table(db::sub(qb.clone().group_by(["products.id"]), "aggregate_table"))
        .count()
        .await?;
    qb = prioritize_available(qb).await?;
    qb = apply_sorting(qb, &params).await?;

    let limit = u64::from(toolbar::limit(&params).await?);
    let page = pagination::current_page();

    let ids: Vec<u32> = qb.for_page(page, limit).pluck("products.id").await?;

    let found = Product::query().filter(Product::id.is_in(&ids)).get().await?;
    let products = ids
        .iter()
        .filter_map(|id| found.iter().find(|product| product.id == *id).cloned())
        .collect();

    Ok(ProductPage {
        products,
        total,
        per_page: limit,
        current_page: page,
    })
}

/// Port of `applyCategoryFilter`.
fn apply_category_filter(qb: Builder, params: &Map<String, Value>) -> Builder {
    match filled(params, "category_id") {
        Some(category_ids) => qb
            .left_join(
                "product_categories",
                col("product_categories.product_id").eq(col("products.id")),
            )
            .filter(col("product_categories.category_id").is_in(explode(&category_ids))),
        None => qb,
    }
}

/// Port of `applyChannelFilter`: `where()` given the exploded ids binds the first of them.
fn apply_channel_filter(qb: Builder, params: &Map<String, Value>) -> Builder {
    match filled(params, "channel_id") {
        Some(channel_ids) => qb
            .left_join(
                "product_channels",
                col("products.id").eq(col("product_channels.product_id")),
            )
            .filter(col("product_channels.channel_id").eq(explode(&channel_ids).swap_remove(0))),
        None => qb,
    }
}

/// Port of `applyTypeFilter`.
fn apply_type_filter(mut qb: Builder, params: &Map<String, Value>) -> Builder {
    let Some(product_type) = filled(params, "type") else {
        return qb;
    };

    qb = qb.filter(col("products.type").eq(product_type.clone()));

    if product_type == "simple" && filled(params, "exclude_customizable_products").is_some() {
        qb = qb
            .left_join(
                "product_customizable_options",
                col("products.id").eq(col("product_customizable_options.product_id")),
            )
            .filter(col("product_customizable_options.id").is_null());
    }

    qb
}

/// `[convertToBasePrice(current($range)), convertToBasePrice(end($range))]`.
async fn base_price_range(range: &str) -> laravel::Result<(f64, f64)> {
    let range = explode(range);
    let core = core::load().await?;

    let low = core.convert_to_base_price(amount(&range[0]), None).await?;
    let high = core
        .convert_to_base_price(amount(&range[range.len() - 1]), None)
        .await?;

    Ok((low, high))
}

/// Port of `applyPriceFilter`.
async fn apply_price_filter(qb: Builder, params: &Map<String, Value>) -> laravel::Result<Builder> {
    let Some(price) = filled(params, "price") else {
        return Ok(qb);
    };

    let (low, high) = base_price_range(&price).await?;

    Ok(qb.filter(col("product_price_indices.min_price").between(low, high)))
}

/// Port of `applyPriceAttributeFilters`.
async fn apply_price_attribute_filters(
    mut qb: Builder,
    params: &Map<String, Value>,
    filterable: &[Attribute],
) -> laravel::Result<Builder> {
    for attribute in filterable {
        if attribute.r#type != "price" || attribute.code == "price" {
            continue;
        }

        let Some(range) = filled(params, &attribute.code) else {
            continue;
        };

        let alias = format!("{}_price_range_values", attribute.code);
        let (low, high) = base_price_range(&range).await?;

        qb = qb
            .left_join(
                format!("product_attribute_values as {alias}"),
                col("products.id").eq(col(format!("{alias}.product_id")))
                    & col(format!("{alias}.attribute_id")).eq(attribute.id),
            )
            .filter(col(format!("{alias}.float_value")).between(low, high));
    }

    Ok(qb)
}

/// Port of `applyCoreAttributeFilters`: name (with its synonyms), status, visibility and url key.
async fn apply_core_attribute_filters(
    mut qb: Builder,
    params: &Map<String, Value>,
    filterable: &[Attribute],
) -> laravel::Result<Builder> {
    for attribute in filterable
        .iter()
        .filter(|attribute| CORE_FILTER_CODES.contains(&attribute.code.as_str()))
    {
        let alias = format!("{}_product_attribute_values", attribute.code);

        qb = qb
            .left_join(
                format!("product_attribute_values as {alias}"),
                col("products.id").eq(col(format!("{alias}.product_id"))),
            )
            .filter(col(format!("{alias}.attribute_id")).eq(attribute.id));

        let text_value = col(format!("{alias}.text_value"));

        match attribute.code.as_str() {
            "name" => {
                let name = params.get("name").map(display).unwrap_or_default();
                let synonyms = synonyms_by_query(&urldecode(&name)).await?;

                let matches = synonyms
                    .iter()
                    .map(|synonym| text_value.clone().like(format!("%{synonym}%")))
                    .reduce(|matched, condition| matched | condition);

                if let Some(matches) = matches {
                    qb = qb.filter(matches);
                }
            }
            "url_key" => {
                qb = match filled(params, "url_key") {
                    None => qb.filter(text_value.is_not_null()),
                    Some(url_key) => qb.filter(text_value.like(format!("%{}%", urldecode(&url_key)))),
                };
            }
            code => {
                if params.get(code).is_none_or(Value::is_null) {
                    continue;
                }

                // PHP's untyped `1`, which a boolean column reads as true as an integer one reads 1...
                qb = qb.filter(col(format!("{alias}.{}", attribute.column_name())).eq("1"));
            }
        }
    }

    Ok(qb)
}

/// Port of `applyCustomAttributeFilters`: every other filterable attribute, matched by the product
/// or by one of its variants.
fn apply_custom_attribute_filters(
    mut qb: Builder,
    params: &Map<String, Value>,
    filterable: &[Attribute],
) -> laravel::Result<Builder> {
    let custom: Vec<&Attribute> = filterable
        .iter()
        .filter(|attribute| !CORE_FILTER_CODES.contains(&attribute.code.as_str()) && attribute.r#type != "price")
        .collect();

    if custom.is_empty() {
        return Ok(qb);
    }

    let connection = db::default_connection()?;
    let mut either: Option<Condition> = None;

    for (table, table_alias) in [
        ("products", "product_attribute_values"),
        ("variants", "variant_attribute_values"),
    ] {
        let mut all: Option<Condition> = None;

        for attribute in &custom {
            let alias = format!("{}_{table_alias}", attribute.code);
            let column = format!("{alias}.{}", attribute.column_name());

            qb = qb.left_join(
                format!("product_attribute_values as {alias}"),
                col(format!("{table}.id")).eq(col(format!("{alias}.product_id")))
                    & col(format!("{alias}.attribute_id")).eq(attribute.id),
            );

            let values = explode(&params.get(&attribute.code).map(display).unwrap_or_default());

            let condition = if matches!(attribute.r#type.as_str(), "checkbox" | "multiselect") {
                let mut any: Option<Condition> = None;

                for value in values {
                    let literal = connection.escape(value)?;
                    // `db_grammar()->findInSet()`: the value as a whole element of the stored list...
                    let found = Condition::from(db::raw!(AssertSqlSafe(format!(
                        "{} = ANY(STRING_TO_ARRAY(\"{alias}\".\"{}\", ','))",
                        literal.as_str(),
                        attribute.column_name()
                    ))));

                    any = Some(match any {
                        Some(any) => any | found,
                        None => found,
                    });
                }

                any
            } else {
                Some(col(column).is_in(values))
            };

            if let Some(condition) = condition {
                all = Some(match all {
                    Some(all) => all & condition,
                    None => condition,
                });
            }
        }

        if let Some(all) = all {
            either = Some(match either {
                Some(either) => either | all,
                None => all,
            });
        }
    }

    if let Some(either) = either {
        qb = qb.filter(either);
    }

    Ok(qb.group_by(["products.id"]))
}

/// Channel setting shared by the catalog, custom storefront lists and search integrations.
pub async fn unavailable_last() -> laravel::Result<bool> {
    Ok(core::load()
        .await?
        .config_flag("catalog.products.storefront.unavailable_last"))
}

/// Prepend availability to a query over `products` before applying its own ranking and pagination.
/// An active variant is enough even when a different variant matched a filter.
pub async fn prioritize_available(qb: Builder) -> laravel::Result<Builder> {
    if !unavailable_last().await? {
        return Ok(qb);
    }
    let core = core::load().await?;
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;
    let locale = core.requested_locale_code_in_requested_channel();
    let backorders = core.config_flag("catalog.inventory.stock_options.back_orders");
    let available = db::raw!(
        "CASE products.type
        WHEN 'downloadable' THEN EXISTS (SELECT 1 FROM product_downloadable_links dl WHERE dl.product_id=products.id)
        WHEN 'booking' THEN EXISTS (
            SELECT 1 FROM booking_products b WHERE b.product_id=products.id
            AND (b.available_to IS NULL OR b.available_to >= CURRENT_TIMESTAMP)
            AND CASE b.type WHEN 'appointment' THEN true WHEN 'event' THEN EXISTS (
                SELECT 1 FROM booking_product_event_tickets t WHERE t.booking_product_id=b.id AND t.qty>0)
                ELSE b.qty>0 END)
        WHEN 'bundle' THEN NOT EXISTS (
            SELECT 1 FROM product_bundle_options o WHERE o.product_id=products.id AND o.is_required AND NOT EXISTS (
                SELECT 1 FROM product_bundle_option_products l
                JOIN product_flat f ON f.product_id=l.product_id AND f.channel={channel.code} AND f.locale={locale}
                LEFT JOIN product_inventory_indices i ON i.product_id=l.product_id AND i.channel_id={channel.id}
                WHERE l.product_bundle_option_id=o.id AND NOT EXISTS (SELECT 1 FROM product_sale_holds h WHERE h.product_id=l.product_id) AND (f.manage_stock IS NOT TRUE OR
                    (f.type='simple' AND {backorders}) OR COALESCE(i.qty,0)>=l.qty)))
        WHEN 'grouped' THEN EXISTS (
            SELECT 1 FROM product_grouped_products g
            JOIN product_flat f ON f.product_id=g.associated_product_id AND f.channel={channel.code} AND f.locale={locale}
            LEFT JOIN product_inventory_indices i ON i.product_id=f.product_id AND i.channel_id={channel.id}
            WHERE g.product_id=products.id AND f.status AND NOT EXISTS (SELECT 1 FROM product_sale_holds h WHERE h.product_id=f.product_id) AND
                (f.manage_stock IS NOT TRUE OR (f.type='simple' AND {backorders}) OR i.qty>0))
        ELSE EXISTS (
            SELECT 1 FROM products unit
            JOIN product_flat f ON f.product_id=unit.id AND f.channel={channel.code} AND f.locale={locale}
            LEFT JOIN product_inventory_indices i ON i.product_id=unit.id AND i.channel_id={channel.id}
            WHERE (unit.id=products.id OR unit.parent_id=products.id) AND unit.type IN ('simple','virtual')
            AND f.status AND NOT EXISTS (SELECT 1 FROM product_sale_holds h WHERE h.product_id=unit.id) AND (f.manage_stock IS NOT TRUE OR (unit.type='simple' AND {backorders}) OR i.qty>0))
        END"
    );
    Ok(qb.order_by(available.desc()))
}

/// Port of `applySorting`: by the sort attribute's lowest value in the requested channel and
/// locale, the lowest indexed price, or the creation date.
async fn apply_sorting(mut qb: Builder, params: &Map<String, Value>) -> laravel::Result<Builder> {
    let order = toolbar::order(params).await?;

    if order.order == "rand" {
        return Ok(qb.order_by(db::random()));
    }

    let descending = order.order.eq_ignore_ascii_case("desc");

    match attributes::find_by_code(order.sort).await? {
        Some(attribute) if attribute.code == "price" => {
            let lowest = db::raw!("MIN(product_price_indices.min_price)");
            qb = qb.order_by(if descending { lowest.desc() } else { lowest.asc() });
        }
        Some(attribute) => {
            let alias = "sort_product_attribute_values";
            let core = core::load().await?;

            let mut on = col("products.id").eq(col(format!("{alias}.product_id")))
                & col(format!("{alias}.attribute_id")).eq(attribute.id);

            if attribute.value_per_channel {
                on &= col(format!("{alias}.channel")).eq(core.requested_channel_code());
            }

            if attribute.value_per_locale {
                on &= col(format!("{alias}.locale")).eq(core.requested_locale_code());
            }

            let lowest = col(format!("{alias}.{}", attribute.column_name())).min();

            qb = qb
                .left_join(format!("product_attribute_values as {alias}"), on)
                .order_by(if descending { lowest.desc() } else { lowest.asc() });
        }
        None => {
            let created_at = col("products.created_at");
            qb = qb.order_by(if descending {
                created_at.desc()
            } else {
                created_at.asc()
            });
        }
    }

    Ok(qb.group_by(["products.id"]).order_by(col("products.id").desc()))
}

/// Port of `DatabaseEngine::getMaxPrice`: the highest indexed minimal price for the current
/// customer group (or the highest value of another price attribute), in a category when given.
pub async fn max_price(params: &Map<String, Value>) -> laravel::Result<f64> {
    if storefront_driver().await? != SearchEngine::Database {
        return ElasticSearchEngine.get_max_price(params).await;
    }

    let attribute_code = params
        .get("attribute_code")
        .filter(|code| !code.is_null())
        .map_or_else(|| String::from("price"), display);

    if attribute_code == "price" {
        let group = crate::customer::current_group().await?;

        let mut query = db::table("products")
            .left_join(
                "product_price_indices",
                col("products.id").eq(col("product_price_indices.product_id")),
            )
            .left_join(
                "product_categories",
                col("products.id").eq(col("product_categories.product_id")),
            )
            .filter(col("product_price_indices.customer_group_id").eq(group.id));

        if let Some(category_id) = filled(params, "category_id") {
            query = query.filter(col("product_categories.category_id").eq(category_id));
        }

        let max: Option<laravel::numeric::Decimal> = query.max("min_price").await?;

        return Ok(max.and_then(|max| max.to_f64()).unwrap_or(0.0));
    }

    let Some(attribute) = attributes::find_by_code(&attribute_code).await? else {
        return Ok(0.0);
    };

    if attribute.r#type != "price" {
        return Ok(0.0);
    }

    let mut query = db::table("products").left_join(
        "product_attribute_values as attr_pav",
        col("products.id").eq(col("attr_pav.product_id")) & col("attr_pav.attribute_id").eq(attribute.id),
    );

    if let Some(category_id) = filled(params, "category_id") {
        query = query
            .left_join(
                "product_categories",
                col("products.id").eq(col("product_categories.product_id")),
            )
            .filter(col("product_categories.category_id").eq(category_id));
    }

    let max: Option<laravel::numeric::Decimal> = query.max("attr_pav.float_value").await?;

    Ok(max.and_then(|max| max.to_f64()).unwrap_or(0.0))
}
