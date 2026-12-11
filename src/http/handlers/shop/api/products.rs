//! `Webkul\Shop\Http\Controllers\API\ProductController` and `APIController`: the storefront's
//! product listings.

use laravel::db::{self, col};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use super::super::{input, json_resource};
use crate::customer::current_customer;
use crate::http::middleware::preview::without_preview_parameters;
use crate::image_cache;
use crate::marketing::search_terms::{Search, UpdateCreateSearchTerm};
use crate::models::product::Product;
use crate::product::listing::{self, ProductPage};
use crate::product::search::storefront_suggestions;
use crate::shop::catalog_api_cache::CatalogApiCache;
use crate::shop::resources::{paginated_collection, product_card_resource};
use crate::support::core::{self, config::display};
use crate::support::translator;

/// `app(CatalogApiCache::class)` for the request.
pub async fn catalog_api_cache() -> laravel::Result<CatalogApiCache> {
    let customer = current_customer().await;
    let pinned = image_cache::registry().await?.pinned_theme();

    Ok(CatalogApiCache::new(customer.as_ref(), pinned.as_deref()))
}

/// Port of `APIController::catalogCacheHeaders`: guests' catalog responses may be cached publicly,
/// once per session cookie; customers' are private.
pub fn with_catalog_cache_headers(cache: &CatalogApiCache, value: Value) -> Response {
    let response = Json(value).into_response();

    if cache.should_cache() {
        response.with_headers([("Cache-Control", "max-age=60, public"), ("Vary", "Cookie")])
    } else {
        response.with_headers([("Cache-Control", "no-cache, private")])
    }
}

/// `request()->query()`, once the `preview` middleware dropped its parameters.
fn query() -> Map<String, Value> {
    without_preview_parameters(core::current().request().query.clone())
}

/// `ProductCardResource::collection($products)`, for the customer signed in through the
/// `customer` guard.
async fn product_cards(products: &[Product]) -> laravel::Result<Vec<Value>> {
    let customer_id = current_customer().await.map(|customer| customer.id);

    let mut cards = Vec::with_capacity(products.len());
    for product in products {
        cards.push(product_card_resource(product, customer_id).await?);
    }

    Ok(cards)
}

async fn page_collection(page: ProductPage) -> laravel::Result<Value> {
    let cards = product_cards(&page.products).await?;

    paginated_collection(cards, page.total, page.per_page, page.current_page)
}

/// Port of `ProductController::getProducts`: the storefront listing for the query.
async fn get_products(query: &str) -> laravel::Result<ProductPage> {
    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))?;

    let mut params = self::query();
    params.insert(String::from("query"), json!(query));
    params.insert(String::from("channel_id"), json!(channel_id));
    params.insert(String::from("status"), json!(1));
    params.insert(String::from("visible_individually"), json!(1));

    listing::get_all(params).await
}

/// `shop.api.products.index`: the listing for a search, else the cached catalog listing.
pub async fn index() -> laravel::Result<Response> {
    let params = query();

    // `resolveSearchQueryData()`: the engine's suggestion for the query unless `suggest=0`, else
    // the original query.
    let original = params.get("query").map(display).unwrap_or_default();

    let effective = if params.get("suggest").and_then(Value::as_str) == Some("0") {
        None
    } else {
        storefront_suggestions(Some(&original)).await?
    };

    let original = effective.unwrap_or(original);

    if !original.is_empty() {
        let products = get_products(&original).await?;

        let filters = match input() {
            Value::Object(input) => input
                .keys()
                .filter(|key| !matches!(key.as_str(), "mode" | "sort" | "limit"))
                .count(),
            _ => 0,
        };

        if filters == 1 {
            let channel_id = core::load()
                .await?
                .current_channel()
                .map(|channel| channel.id)
                .unwrap_or_default();

            UpdateCreateSearchTerm {
                search: Search {
                    term: original.clone(),
                    results: u32::try_from(products.total).unwrap_or(u32::MAX),
                    channel_id,
                    locale: translator::locale(),
                },
            }
            .dispatch()
            .await?;
        }

        return Ok(Json(page_collection(products).await?).into_response());
    }

    let cache = catalog_api_cache().await?;

    let data: Value = cache
        .remember("products", &Value::Object(params), || async {
            page_collection(get_products("").await?).await
        })
        .await?;

    Ok(with_catalog_cache_headers(&cache, data))
}

/// The products linked to the product through the pivot table, at most the configured number.
async fn linked_products(id: u32, table: &str, config_key: &str) -> laravel::Result<Response> {
    let product = Product::find(id).await?.ok_or_else(|| laravel::abort(404))?;

    let limit = core::load().await?.config_data(config_key);

    let mut query = db::table(table)
        .filter(col("parent_id").eq(product.id))
        .select(["child_id"]);

    if let Some(limit) = crate::product::data::to_number(&limit) {
        query = query.limit(limit.max(0.0) as u64);
    }

    let ids: Vec<u32> = query.pluck("child_id").await?;

    let found = Product::query().filter(Product::id.is_in(&ids)).get().await?;
    let products: Vec<Product> = ids
        .iter()
        .filter_map(|id| found.iter().find(|product| product.id == *id).cloned())
        .collect();

    Ok(json_resource(json!(product_cards(&products).await?)))
}

/// `shop.api.products.related.index`.
pub async fn related(Params(id): Params<u32>) -> laravel::Result<Response> {
    linked_products(
        id,
        "product_relations",
        "catalog.products.product_view_page.no_of_related_products",
    )
    .await
}

/// `shop.api.products.up_sell.index`.
pub async fn up_sell(Params(id): Params<u32>) -> laravel::Result<Response> {
    linked_products(
        id,
        "product_up_sells",
        "catalog.products.product_view_page.no_of_up_sells_products",
    )
    .await
}
