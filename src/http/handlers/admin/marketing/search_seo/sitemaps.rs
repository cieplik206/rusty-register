//! Port of `Webkul\Admin\Http\Controllers\Marketing\SearchSEO\SitemapController`.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::search_seo::sitemaps::SitemapDataGrid;
use crate::http::handlers::admin::marketing::{input_id, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message, request_only};
use crate::models::core::Channel;
use crate::models::sitemap::Sitemap;
use crate::sitemap::{self, jobs::ProcessSitemap};
use crate::support::translator::trans;

/// `store`'s rules. PHP's path pattern `^(?!.*\/\/)[\w\-\.\/]+$` is checked as the allowed
/// characters and the absence of `//`, since Rust patterns have no look-ahead.
#[laravel::input]
#[validate(anyone)]
pub struct StoreSitemap {
    #[validate(required, regex(r"\A[\w\-\.]+\z"), ends_with(".xml"))]
    file_name: Option<String>,
    #[validate(
        required,
        starts_with("/"),
        regex(r"\A[\w\-\./]+\z"),
        not_regex("//"),
        ends_with("/")
    )]
    path: Option<String>,
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
}

/// `update`'s rules.
#[laravel::input]
#[validate(anyone)]
pub struct UpdateSitemap {
    #[validate(required, exists("sitemaps", "id"))]
    id: Option<u32>,
    #[validate(required, regex(r"\A[\w\-\.]+\z"), ends_with(".xml"))]
    file_name: Option<String>,
    #[validate(
        required,
        starts_with("/"),
        regex(r"\A[\w\-\./]+\z"),
        not_regex("//"),
        ends_with("/")
    )]
    path: Option<String>,
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
}

/// `ProcessSitemap::dispatch($sitemap)`.
async fn process(sitemap: Sitemap) -> laravel::Result<()> {
    ProcessSitemap { sitemap }.dispatch().await?;

    Ok(())
}

/// `admin.marketing.search_seo.sitemaps.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(SitemapDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.search-seo.sitemaps.index", ()).into_response())
}

/// `admin.marketing.search_seo.sitemaps.store`: the sitemap is generated in the background.
pub async fn store(Valid(_form): Valid<StoreSitemap>) -> laravel::Result<Json<Value>> {
    let sitemap = sitemap::create(&request_only(&["file_name", "path", "channels"])).await?;

    process(sitemap).await?;

    Ok(message("admin::app.marketing.search-seo.sitemaps.index.create.success"))
}

/// `admin.marketing.search_seo.sitemaps.edit`: the sitemap with its channels' ids.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let sitemap = Sitemap::find_or_fail(id).await?;
    let channels: Vec<u32> = sitemap
        .channels()
        .query()
        .order_by(Channel::id)
        .get()
        .await?
        .into_iter()
        .map(|channel| channel.id)
        .collect();

    let mut data = serde_json::to_value(&sitemap)?;
    if let Value::Object(data) = &mut data {
        data.insert("channels".to_owned(), json!(channels));
    }

    Ok(Json(json!({ "data": data })))
}

/// `admin.marketing.search_seo.sitemaps.update`: the sitemap to update comes as `id`.
pub async fn update(Valid(_form): Valid<UpdateSitemap>) -> laravel::Result<Json<Value>> {
    let sitemap = sitemap::update(&request_only(&["file_name", "path", "channels"]), input_id()).await?;

    process(sitemap).await?;

    Ok(message("admin::app.marketing.search-seo.sitemaps.index.edit.success"))
}

/// `admin.marketing.search_seo.sitemaps.delete`: the generated files go with the sitemap.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let sitemap = Sitemap::find_or_fail(id).await?;

    sitemap::delete_from_storage(&sitemap).await?;

    match sitemap::delete(id).await {
        Ok(()) => Ok(message("admin::app.marketing.search-seo.sitemaps.index.edit.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans(
                "admin::app.marketing.search-seo.sitemaps.delete-failed",
                &[("name", "admin::app.marketing.search-seo.sitemaps.index.sitemap")],
            ),
        )),
    }
}
