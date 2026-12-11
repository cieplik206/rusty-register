//! Port of `packages/Webkul/FPC/tests`.

use std::sync::{Arc, Mutex};

use app::models::category::{Category, CategoryTranslation};
use app::models::core::Locale;
use app::models::product::Product;
use laravel::model::create;
use serde_json::Value;

mod category_cache_invalidation;
mod customer_page_cache;
mod disabled_price_cache_invalidation;
mod event_subscription;
mod full_page_cache_configuration;
mod page_cache_invalidation;
mod price_cache_invalidation;
mod product_cache_invalidation;
mod products_per_page_config;
mod section_cache_invalidation;
mod storefront_listeners_cache_invalidation;
mod unit;

/// `$product->url_key`.
async fn url_key(product: &Product) -> laravel::Result<String> {
    Ok(product
        .attribute_value("url_key")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

/// `$request->getPathInfo()`: the path of a page request's URL.
fn path_of(url: &str) -> &str {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    without_scheme.find('/').map_or("/", |index| &without_scheme[index..])
}

/// `$request->getHost()`: the host of a page request's URL.
fn host_of(url: &str) -> &str {
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = without_scheme.split('/').next().unwrap_or_default();
    authority.split(':').next().unwrap_or_default()
}

/// `CategoryTranslation::factory()->create([...])`: a translation of the category carrying the
/// slug in the locale.
async fn translate_category(category: &Category, slug: &str, locale: &str) -> laravel::Result<()> {
    let locale_id = Locale::query()
        .filter(Locale::code.eq(locale))
        .first()
        .await?
        .map(|locale| locale.id);

    create!(CategoryTranslation::factory() {
        category_id: category.id,
        locale: locale,
        locale_id: locale_id,
        slug: slug,
    })
    .await?;

    Ok(())
}

/// The `$sequence` array a test's listeners append to, as a service the listeners inject. Clones
/// append to the same sequence.
#[derive(Clone, Debug, Default)]
pub struct Sequence(Arc<Mutex<Vec<Value>>>);

impl Sequence {
    pub fn push(&self, entry: Value) {
        self.0.lock().unwrap_or_else(|error| error.into_inner()).push(entry);
    }

    pub fn entries(&self) -> Vec<Value> {
        self.0.lock().unwrap_or_else(|error| error.into_inner()).clone()
    }
}
