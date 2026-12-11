//! `Webkul\Shop\Http\Controllers\API\CoreController`: the countries and their states the address
//! forms offer.

use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::json;
use crate::support::core;

/// `shop.api.core.countries`: each country's id, code and name.
pub async fn countries() -> laravel::Result<Response> {
    let core = core::load().await?;
    core.load_countries().await?;

    let countries: Vec<Value> = match core.view_data("countries") {
        Some(Value::Array(countries)) => countries
            .iter()
            .map(|country| {
                json!({
                    "id": country["id"],
                    "code": country["code"],
                    "name": country["name"],
                })
            })
            .collect(),
        _ => Vec::new(),
    };

    Ok(json(StatusCode::OK, json!({ "data": countries })))
}

/// `shop.api.core.states`: the states grouped by their country's code, an empty list when there
/// are none.
pub async fn states() -> laravel::Result<Response> {
    let core = core::load().await?;
    core.load_countries().await?;

    let grouped = match core.view_data("groupedStatesByCountries") {
        Some(Value::Object(grouped)) if !grouped.is_empty() => Value::Object(grouped),
        _ => json!([]),
    };

    Ok(json(StatusCode::OK, json!({ "data": grouped })))
}
