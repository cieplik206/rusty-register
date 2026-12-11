//! Port of `Webkul\Admin\Http\Controllers\Marketing\SearchSEO\URLRewriteController`.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::admin::data_grids::marketing::search_seo::url_rewrites::URLRewriteDataGrid;
use crate::http::handlers::admin::catalog::MassDestroyRequest;
use crate::http::handlers::admin::marketing::{InText, input_id, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::marketing::events::{URLRewriteUpdated, URLRewriteUpdating};
use crate::marketing::{URL_REWRITES, create_url_rewrite, delete_url_rewrite};
use crate::models::marketing::URLRewrite;
use crate::support::translator::trans;

/// The rules `store` and `update` share.
#[laravel::input]
#[validate(anyone)]
pub struct URLRewriteRequest {
    #[validate(required, InText(&["category", "product", "cms_page"]))]
    entity_type: Option<Value>,
    #[validate(required, max_length(255))]
    request_path: Option<String>,
    #[validate(required, max_length(255))]
    target_path: Option<String>,
    #[validate(required, InText(&["301", "302"]))]
    redirect_type: Option<Value>,
    #[validate(required, exists("locales", "code"))]
    locale: Option<String>,
}

impl URLRewriteRequest {
    /// `request()->only([...])` of the validated fields.
    fn data(&self) -> Value {
        json!({
            "entity_type": self.entity_type,
            "request_path": self.request_path,
            "target_path": self.target_path,
            "redirect_type": self.redirect_type,
            "locale": self.locale,
        })
    }
}

/// `admin.marketing.search_seo.url_rewrites.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(URLRewriteDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.search-seo.url-rewrites.index", ()).into_response())
}

/// `admin.marketing.search_seo.url_rewrites.store`.
pub async fn store(Valid(form): Valid<URLRewriteRequest>) -> laravel::Result<Json<Value>> {
    create_url_rewrite(&form.data()).await?;

    Ok(message(
        "admin::app.marketing.search-seo.url-rewrites.index.create.success",
    ))
}

/// `admin.marketing.search_seo.url_rewrites.update`: the rewrite to update comes as `id`.
pub async fn update(Valid(form): Valid<URLRewriteRequest>) -> laravel::Result<Json<Value>> {
    let id = input_id();

    URLRewrite::find_or_fail(id).await?;

    URLRewriteUpdating { url_rewrite_id: id }.dispatch().await?;

    URL_REWRITES.update(&form.data(), id).await?;

    URLRewriteUpdated {
        url_rewrite: URLRewrite::find_or_fail(id).await?,
    }
    .dispatch()
    .await?;

    Ok(message(
        "admin::app.marketing.search-seo.url-rewrites.index.edit.success",
    ))
}

/// `admin.marketing.search_seo.url_rewrites.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match delete_url_rewrite(id).await {
        Ok(()) => Ok(message("admin::app.marketing.search-seo.url-rewrites.index.edit.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans("admin::app.marketing.search-seo.url-rewrites.delete-failed", &[]),
        )),
    }
}

/// `admin.marketing.search_seo.url_rewrites.mass_delete`: deletes the listed rewrites that exist.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    let result: laravel::Result<()> = async {
        for id in form.indices {
            if URLRewrite::find(id).await?.is_some() {
                delete_url_rewrite(id).await?;
            }
        }

        Ok(())
    }
    .await;

    match result {
        Ok(()) => Ok(
            message("admin::app.marketing.search-seo.url-rewrites.index.datagrid.mass-delete-success").into_response(),
        ),
        Err(error) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            error.to_string(),
        )),
    }
}
