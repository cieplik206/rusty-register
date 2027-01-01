//! Port of `packages/Webkul/Marketing/src/Listeners/{Page,Product,Category}.php`: the URL
//! rewrites that follow the URL keys of content pages, products and categories.

use laravel::db::{self, col};
use laravel::event::{Event, listener};
use serde_json::{Value, json};

use super::{URL_REWRITES, create_url_rewrite, delete_url_rewrite};
use crate::cms::events::{PageCreated, PageDeleting, PageUpdating};
use crate::events::{CategoryCreated, CategoryDeleting, CategoryUpdating, ProductDeleting, ProductUpdating};
use crate::models::category::CategoryTranslation;
use crate::models::cms::PageTranslation;
use crate::models::marketing::URLRewrite;
use crate::models::product::Product;
use crate::support::core;
use crate::support::core::config::{display, is_truthy};
use crate::support::core::repositories::RepositoryEntityDeleted;
use crate::support::translator;

/// `PERMANENT_REDIRECT_CODE` of each listener.
const PERMANENT_REDIRECT_CODE: u32 = 301;

/// The page's translation in the locale (`$page->translate($locale)`).
async fn translation(page_id: u32, locale: &str) -> laravel::Result<Option<PageTranslation>> {
    PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(page_id))
        .filter(PageTranslation::locale.eq(locale))
        .first()
        .await
}

/// Deletes the page's rewrites of the request path in the locale, each announced with
/// `marketing.search_seo.url_rewrites.delete.before`.
async fn delete_rewrites_from(request_path: &str, locale: &str) -> laravel::Result<()> {
    let url_rewrites = URLRewrite::query()
        .filter(URLRewrite::entity_type.eq("cms_page"))
        .filter(URLRewrite::request_path.eq(request_path))
        .filter(URLRewrite::locale.eq(locale))
        .get()
        .await?;

    delete_each(url_rewrites).await
}

/// Deletes each rewrite between `marketing.search_seo.url_rewrites.delete.*`.
async fn delete_each(url_rewrites: Vec<URLRewrite>) -> laravel::Result<()> {
    for url_rewrite in url_rewrites {
        delete_url_rewrite(url_rewrite.id).await?;
    }

    Ok(())
}

/// The rewrites of products and categories whose column matches the value
/// (`['entity_type', 'IN', ['category', 'product']], $column => $value`).
async fn catalog_rewrites(target: bool, path: &str) -> laravel::Result<Vec<URLRewrite>> {
    let query = URLRewrite::query().filter(URLRewrite::entity_type.is_in(["category", "product"]));

    let query = if target {
        query.filter(URLRewrite::target_path.eq(path))
    } else {
        query.filter(URLRewrite::request_path.eq(path))
    };

    query.get().await
}

/// The request's input, empty outside a request.
fn request_input() -> Value {
    core::try_current()
        .map(|core| Value::Object(core.request().input.clone()))
        .unwrap_or(Value::Null)
}

/// Port of `Page::afterCreate`: a new page's URL key no longer redirects elsewhere.
#[listener]
pub async fn after_create(event: Event<PageCreated>) -> laravel::Result<()> {
    let locale = translator::locale();

    // `$page->url_key`: the translation of the current locale, else the fallback locale.
    let mut url_key = None;
    for code in [locale.clone(), translator::fallback_locale()] {
        if let Some(translation) = translation(event.page.id, &code).await? {
            url_key = Some(translation.url_key);
            break;
        }
    }

    let Some(url_key) = url_key else {
        return Ok(());
    };

    delete_rewrites_from(&url_key, &locale).await
}

/// Port of `Page::beforeUpdate`: a changed URL key redirects permanently from the old one.
#[listener]
pub async fn before_update(event: Event<PageUpdating>) -> laravel::Result<()> {
    let Some(core) = core::try_current() else {
        return Ok(());
    };
    let input = &core.request().input;

    let locale = input
        .get("locale")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(translator::locale);

    let Some(old_url_key) = translation(event.page_id, &locale)
        .await?
        .map(|translation| translation.url_key)
        .filter(|url_key| !url_key.is_empty() && url_key != "0")
    else {
        return Ok(());
    };

    let current_url_key = input
        .get(&locale)
        .and_then(|translation| translation.get("url_key"))
        .cloned()
        .unwrap_or(Value::Null);

    if current_url_key.as_str() == Some(old_url_key.as_str()) {
        return Ok(());
    }

    // `deleteWhere([...])`: one query, announced once.
    db::table("url_rewrites")
        .filter(col("entity_type").eq("cms_page"))
        .filter(col("target_path").eq(old_url_key.as_str()))
        .filter(col("locale").eq(locale.as_str()))
        .delete()
        .await?;

    RepositoryEntityDeleted {
        repository: URL_REWRITES.class,
        id: 0,
    }
    .dispatch()
    .await?;

    create_url_rewrite(&json!({
        "entity_type": "cms_page",
        "request_path": old_url_key,
        "target_path": current_url_key,
        "locale": locale,
        "redirect_type": PERMANENT_REDIRECT_CODE,
    }))
    .await?;

    Ok(())
}

/// Port of `Page::beforeDelete`: the rewrites of every URL key the page had go with it.
#[listener]
pub async fn before_delete(event: Event<PageDeleting>) -> laravel::Result<()> {
    let translations = PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(event.page_id))
        .get()
        .await?;

    for translation in translations {
        delete_rewrites_from(&translation.url_key, &translation.locale).await?;
    }

    Ok(())
}

/// Port of `Webkul\Marketing\Listeners\Product::beforeUpdate`: a product whose URL key changes
/// redirects permanently from the old one; one that had none frees the new key of the rewrites
/// that took it.
#[listener]
pub async fn before_product_update(event: Event<ProductUpdating>) -> laravel::Result<()> {
    let input = request_input();

    let Some(current_url_key) = input.get("url_key").filter(|url_key| is_truthy(url_key)).map(display) else {
        return Ok(());
    };

    let Some(product) = Product::find(event.id).await? else {
        return Ok(());
    };

    let url_key = product.attribute_value("url_key").await?;

    let locale = core::try_current()
        .map(|core| core.requested_locale_code())
        .unwrap_or_else(translator::locale);

    redirect_product_url(&url_key, &current_url_key, &locale).await
}

/// The permanent redirect from a product's previous URL key to its new one. A product that had none
/// frees the new key of the rewrites that took it.
pub(crate) async fn redirect_product_url(previous: &Value, current: &str, locale: &str) -> laravel::Result<()> {
    if previous.as_str() == Some(current) {
        return Ok(());
    }

    if !is_truthy(previous) {
        return delete_each(catalog_rewrites(false, current).await?).await;
    }

    let previous = display(previous);

    delete_each(catalog_rewrites(true, &previous).await?).await?;

    create_url_rewrite(&json!({
        "entity_type": "product",
        "request_path": previous,
        "target_path": current,
        "locale": locale,
        "redirect_type": PERMANENT_REDIRECT_CODE,
    }))
    .await?;

    Ok(())
}

/// Port of `Webkul\Marketing\Listeners\Product::beforeDelete`: the rewrites from the product's
/// URL key go with it.
#[listener]
pub async fn before_product_delete(event: Event<ProductDeleting>) -> laravel::Result<()> {
    let Some(product) = Product::find(event.product_id).await? else {
        return Ok(());
    };

    let url_key = display(&product.attribute_value("url_key").await?);

    let url_rewrites = URLRewrite::query()
        .filter(URLRewrite::entity_type.eq("product"))
        .filter(URLRewrite::request_path.eq(url_key.as_str()))
        .get()
        .await?;

    delete_each(url_rewrites).await
}

/// The category's translation in the locale (`$category->translate($locale)`).
async fn category_translation(category_id: u32, locale: &str) -> laravel::Result<Option<CategoryTranslation>> {
    CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category_id))
        .filter(CategoryTranslation::locale.eq(locale))
        .first()
        .await
}

/// Port of `Webkul\Marketing\Listeners\Category::afterCreate`: a new category's slug no longer
/// redirects elsewhere.
#[listener]
pub async fn after_category_create(event: Event<CategoryCreated>) -> laravel::Result<()> {
    // `$category->slug`: the translation of the current locale, else the fallback locale.
    let mut slug = String::new();
    for code in [translator::locale(), translator::fallback_locale()] {
        if let Some(translation) = category_translation(event.category.id, &code).await? {
            slug = translation.slug;
            break;
        }
    }

    delete_each(catalog_rewrites(false, &slug).await?).await
}

/// Port of `Webkul\Marketing\Listeners\Category::beforeUpdate`: a changed slug redirects
/// permanently from the old one.
#[listener]
pub async fn before_category_update(event: Event<CategoryUpdating>) -> laravel::Result<()> {
    let input = request_input();

    let locale = input
        .get("locale")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(translator::locale);

    let Some(old_slug) = category_translation(event.id, &locale)
        .await?
        .map(|translation| translation.slug)
        .filter(|slug| !slug.is_empty() && slug != "0")
    else {
        return Ok(());
    };

    let current_slug = input
        .get(&locale)
        .and_then(|translation| translation.get("slug"))
        .cloned()
        .unwrap_or(Value::Null);

    if current_slug.as_str() == Some(old_slug.as_str()) {
        return Ok(());
    }

    let url_rewrites = URLRewrite::query()
        .filter(URLRewrite::entity_type.is_in(["category", "product"]))
        .filter(URLRewrite::target_path.eq(old_slug.as_str()))
        .filter(URLRewrite::locale.eq(locale.as_str()))
        .get()
        .await?;

    delete_each(url_rewrites).await?;

    create_url_rewrite(&json!({
        "entity_type": "category",
        "request_path": old_slug,
        "target_path": current_slug,
        "locale": locale,
        "redirect_type": PERMANENT_REDIRECT_CODE,
    }))
    .await?;

    Ok(())
}

/// Port of `Webkul\Marketing\Listeners\Category::beforeDelete`: the rewrites of every slug the
/// category had go with it.
#[listener]
pub async fn before_category_delete(event: Event<CategoryDeleting>) -> laravel::Result<()> {
    let translations = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(event.category_id))
        .get()
        .await?;

    for translation in translations {
        let url_rewrites = URLRewrite::query()
            .filter(URLRewrite::entity_type.eq("category"))
            .filter(URLRewrite::request_path.eq(translation.slug.as_str()))
            .filter(URLRewrite::locale.eq(translation.locale.as_str()))
            .get()
            .await?;

        delete_each(url_rewrites).await?;
    }

    Ok(())
}
