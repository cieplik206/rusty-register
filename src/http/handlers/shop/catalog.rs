//! `Webkul\Shop\Http\Controllers\ProductsCategoriesProxyController`: every storefront path no
//! other route takes, answered with the category or product of that slug, or where a URL
//! rewrite sends it.

use std::sync::LazyLock;

use laravel::prelude::*;
use regex::Regex;
use serde_json::{Map, Value, json};

use crate::models::category::{Category, CategoryTranslation};
use crate::models::marketing::URLRewrite;
use crate::models::product::Product;
use crate::models::theme::SectionTranslation;
use crate::product::data::Loader;
use crate::product::repository;
use crate::shop::resources::translated;
use crate::support::core;
use crate::support::routes;
use crate::support::translator;
use crate::support::views;
use crate::support::views::product_view::product_view_data;
use crate::support::views::section_object::section_data;
use crate::support::views::toolbar_object::toolbar_data;
use crate::theme::sections;

/// `ProductsCategoriesProxyController::isSlug`.
static SLUG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([\p{L}\p{N}\p{M}\x{0900}-\x{097F}\x{0590}-\x{05FF}\x{0600}-\x{06FF}\x{0400}-\x{04FF}_-]+/?)+$")
        .expect("the slug pattern compiles")
});

/// `redirect()->to($urlRewrite->target_path, $urlRewrite->redirect_type)`.
fn rewrite_redirect(rewrite: &URLRewrite) -> Response {
    let status = rewrite
        .redirect_type
        .as_deref()
        .and_then(|status| status.parse::<u16>().ok())
        .unwrap_or(302);

    Redirect::to(laravel::url::to(&rewrite.target_path))
        .status(status)
        .into_response()
}

/// Port of `CategoryRepository::findBySlug`: the category with a translation of the slug.
async fn category_by_slug(slug: &str) -> laravel::Result<Option<Category>> {
    let Some(translation) = CategoryTranslation::query()
        .filter(CategoryTranslation::slug.eq(slug))
        .order_by(CategoryTranslation::category_id)
        .first()
        .await?
    else {
        return Ok(None);
    };

    Category::find(translation.category_id).await
}

/// `shop.product_or_category.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if core::is_admin_request(&request) {
        return Err(laravel::abort(404));
    }

    let slug_or_url_key = routes::urldecode(request.path().trim_matches('/'));

    if !SLUG.is_match(&slug_or_url_key) {
        return home_sections().await;
    }

    if let Some(category) = category_by_slug(&slug_or_url_key).await? {
        if !category.is_available_in_channel(None).await? {
            return Err(laravel::abort(404));
        }

        return render_category_page(&category).await;
    }

    if let Some(product) = repository::find_by_slug(&slug_or_url_key).await? {
        require_visible_product(&product).await?;

        let rewrite = URLRewrite::query()
            .filter(URLRewrite::entity_type.eq("product"))
            .filter(URLRewrite::request_path.eq(slug_or_url_key.as_str()))
            .filter(URLRewrite::locale.eq(translator::locale()))
            .first()
            .await?;

        if let Some(rewrite) = rewrite {
            return Ok(rewrite_redirect(&rewrite));
        }

        return render_product_page(&product).await;
    }

    if slug_or_url_key.contains('/') {
        let trimmed_slug = slug_or_url_key.rsplit('/').next().unwrap_or_default().to_owned();

        if let Some(category) = category_by_slug(&trimmed_slug).await?
            && category.is_available_in_channel(None).await?
        {
            return Ok(Redirect::to(laravel::url::to(&trimmed_slug))
                .status(301)
                .into_response());
        }
    }

    let rewrite = URLRewrite::query()
        .filter(URLRewrite::request_path.eq(slug_or_url_key.as_str()))
        .filter(URLRewrite::locale.eq(translator::locale()))
        .first()
        .await?;

    match rewrite {
        Some(rewrite) => Ok(rewrite_redirect(&rewrite)),
        None => Err(laravel::abort(404)),
    }
}

/// `view('shop::home.index', compact('sections'))` for a path that is no slug.
async fn home_sections() -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;

    let sections = sections::get_renderable(channel.id, channel.theme.as_deref().unwrap_or_default()).await?;
    let section_ids: Vec<u32> = sections.iter().map(|section| section.id).collect();
    let translations = SectionTranslation::query()
        .filter(SectionTranslation::section_id.is_in(section_ids))
        .order_by(SectionTranslation::id)
        .get()
        .await?;

    let sections = sections
        .iter()
        .map(|section| section_data(section, &translations))
        .collect::<laravel::Result<Vec<_>>>()?;

    Ok(views::composed("shop::home.index", json!({ "sections": sections })).into_response())
}

/// The category as its page reads it: its columns, its translated attributes and its banner's
/// url (`getBannerUrlAttribute`).
pub async fn category_data(category: &Category) -> laravel::Result<Value> {
    let translations = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .order_by(CategoryTranslation::id)
        .get()
        .await?;
    let field = |value_of: fn(&CategoryTranslation) -> Option<String>| {
        translated(&translations, |translation| translation.locale.as_str(), value_of)
    };

    let mut data = serde_json::to_value(category)?;
    data["name"] = json!(field(|translation| Some(translation.name.clone())));
    data["slug"] = json!(field(|translation| Some(translation.slug.clone())));
    data["url_path"] = json!(field(|translation| translation.url_path.clone()));
    data["description"] = json!(field(|translation| translation.description.clone()));
    data["meta_title"] = json!(field(|translation| translation.meta_title.clone()));
    data["meta_description"] = json!(field(|translation| translation.meta_description.clone()));
    data["meta_keywords"] = json!(field(|translation| translation.meta_keywords.clone()));
    data["logo_alt"] = json!(field(|translation| translation.logo_alt.clone()));
    data["banner_alt"] = json!(field(|translation| translation.banner_alt.clone()));
    data["banner_url"] = match category.banner_path.as_deref().filter(|path| !path.is_empty()) {
        Some(path) => json!(laravel::storage::url(path).await?),
        None => Value::Null,
    };

    Ok(data)
}

/// `view('shop::categories.view', ['category' => .., 'params' => [sort, limit, mode]])`.
pub async fn category_page(category: &Category) -> laravel::Result<Response> {
    if !category.status || !category.is_available_in_channel(None).await? {
        return Err(laravel::abort(404));
    }
    render_category_page(category).await
}

async fn render_category_page(category: &Category) -> laravel::Result<Response> {
    let query = core::current().request().query.clone();

    let mut params = Map::new();
    for key in ["sort", "limit", "mode"] {
        params.insert(key.to_owned(), query.get(key).cloned().unwrap_or(Value::Null));
    }

    let toolbar = toolbar_data(&params).await?;

    Ok(views::composed(
        "shop::categories.view",
        json!({
            "category": category_data(category).await?,
            "params": params,
            "toolbarData": toolbar,
        }),
    )
    .into_response())
}

/// `view('shop::products.view', compact('product'))`.
pub async fn product_page(product: &Product) -> laravel::Result<Response> {
    require_visible_product(product).await?;
    render_product_page(product).await
}

async fn require_visible_product(product: &Product) -> laravel::Result<()> {
    core::load().await?;
    let data = Loader::new().load_flat(product).await?;
    if data.text("url_key").is_none_or(|key| key.is_empty())
        || !data.flag("visible_individually")
        || !data.flag("status")
        || !data.is_available_in_channel(None)
    {
        return Err(laravel::abort(404));
    }
    Ok(())
}

async fn render_product_page(product: &Product) -> laravel::Result<Response> {
    let data = product_view_data(product).await?;
    let canonical = "shop.products.view";
    if data["product"]["customizable_options"]
        .as_array()
        .is_none_or(Vec::is_empty)
        && let Some(view) = views::theme_override(&format!("shop.products.{}", product.r#type))
    {
        return Ok(views::composed_as(canonical, &view, data).into_response());
    }
    Ok(views::composed(canonical, data).into_response())
}
