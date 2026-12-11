//! Port of `Webkul\Product\Helpers\Toolbar`: the storefront listing's page sizes, orders and modes.

use serde_json::{Map, Value};

use super::data::to_number;
use crate::support::core;
use crate::support::translator::trans;

/// `Toolbar::DEFAULT_LIMITS`: the page sizes offered when none usable are configured.
pub const DEFAULT_LIMITS: [u32; 4] = [12, 24, 36, 48];

/// `getAvailableLimits()`: the whole, positive, distinct page sizes of
/// `catalog.products.storefront.products_per_page`, else [`DEFAULT_LIMITS`].
pub async fn available_limits() -> laravel::Result<Vec<u32>> {
    let configured = core::load()
        .await?
        .config_str("catalog.products.storefront.products_per_page");

    let mut limits: Vec<u32> = Vec::new();

    for limit in configured.split(',').map(str::trim) {
        if limit.is_empty() || !limit.chars().all(|character| character.is_ascii_digit()) {
            continue;
        }

        let Ok(limit) = limit.parse::<u32>() else {
            continue;
        };

        if limit > 0 && !limits.contains(&limit) {
            limits.push(limit);
        }
    }

    if limits.is_empty() {
        return Ok(DEFAULT_LIMITS.to_vec());
    }

    Ok(limits)
}

/// `getDefaultLimit()`: the first available page size.
pub async fn default_limit() -> laravel::Result<u32> {
    Ok(available_limits().await?[0])
}

/// One of `getAvailableOrders()`: the `sort` attribute and the `order` direction of a sort value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortOrder {
    pub title: String,
    pub value: &'static str,
    pub sort: &'static str,
    pub order: &'static str,
    pub position: u32,
}

/// `getAvailableOrders()`.
pub fn available_orders() -> Vec<SortOrder> {
    [
        ("from-a-z", "name-asc", "name", "asc"),
        ("from-z-a", "name-desc", "name", "desc"),
        ("latest-first", "created_at-desc", "created_at", "desc"),
        ("oldest-first", "created_at-asc", "created_at", "asc"),
        ("cheapest-first", "price-asc", "price", "asc"),
        ("expensive-first", "price-desc", "price", "desc"),
    ]
    .into_iter()
    .zip(1..)
    .map(|((title, value, sort, order), position)| SortOrder {
        title: trans(&format!("product::app.sort-by.options.{title}"), &[]),
        value,
        sort,
        order,
        position,
    })
    .collect()
}

/// `getDefaultOrder()`: the order `catalog.products.storefront.sort_by` names (`price-desc`
/// unset), failing as `firstOrFail()` does when it names none.
pub async fn default_order() -> laravel::Result<SortOrder> {
    let configured = core::load().await?.config_data("catalog.products.storefront.sort_by");
    let value = match &configured {
        Value::Null => String::from("price-desc"),
        value => core::config::display(value),
    };

    available_orders()
        .into_iter()
        .find(|order| order.value == value)
        .ok_or_else(|| laravel::abort(404))
}

/// `getOrder($params)`: the order of the `sort` parameter, else the default one.
pub async fn order(params: &Map<String, Value>) -> laravel::Result<SortOrder> {
    let Some(sort) = params.get("sort").filter(|sort| !sort.is_null()) else {
        return default_order().await;
    };

    let sort = core::config::display(sort);

    match available_orders().into_iter().find(|order| order.value == sort) {
        Some(order) => Ok(order),
        None => default_order().await,
    }
}

/// `getLimit($params)`: the `limit` parameter when it is an available page size, else the
/// default one.
pub async fn limit(params: &Map<String, Value>) -> laravel::Result<u32> {
    let limit = match params.get("limit").filter(|limit| !limit.is_null()) {
        Some(limit) => to_number(limit).map_or(0, |limit| limit as i64),
        None => i64::from(default_limit().await?),
    };

    let available = available_limits().await?;

    Ok(match u32::try_from(limit) {
        Ok(limit) if available.contains(&limit) => limit,
        _ => default_limit().await?,
    })
}

/// `getAvailableModes()`.
pub const AVAILABLE_MODES: [&str; 2] = ["grid", "list"];

/// `getDefaultMode()`.
pub async fn default_mode() -> laravel::Result<String> {
    let mode = core::load().await?.config_data("catalog.products.storefront.mode");

    Ok(match mode {
        Value::Null => String::from("grid"),
        mode => core::config::display(&mode),
    })
}

/// `getMode($params)`.
pub async fn mode(params: &Map<String, Value>) -> laravel::Result<String> {
    let mode = match params.get("mode").filter(|mode| !mode.is_null()) {
        Some(mode) => core::config::display(mode),
        None => default_mode().await?,
    };

    if AVAILABLE_MODES.contains(&mode.as_str()) {
        Ok(mode)
    } else {
        default_mode().await
    }
}
