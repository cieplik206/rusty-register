//! Port of `Webkul\Admin\Http\Controllers\Marketing\SearchSEO\SearchTermController`.

use laravel::prelude::*;
use serde_json::Value;

use crate::admin::data_grids::marketing::search_seo::search_terms::SearchTermDataGrid;
use crate::http::handlers::admin::catalog::MassDestroyRequest;
use crate::http::handlers::admin::marketing::{input_id, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message, request_only};
use crate::marketing::SEARCH_TERMS;
use crate::models::marketing::SearchTerm;
use crate::support::translator::trans;

/// The rules `store` and `update` share.
#[laravel::input]
#[validate(anyone)]
pub struct SearchTermRequest {
    #[validate(required, max_length(255))]
    term: Option<String>,
    #[validate(url("http", "https"))]
    redirect_url: Option<String>,
    #[validate(required, exists("channels", "id"))]
    channel_id: Option<u32>,
    #[validate(required, exists("locales", "code"))]
    locale: Option<String>,
}

/// `admin.marketing.search_seo.search_terms.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(SearchTermDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.search-seo.search-terms.index", ()).into_response())
}

/// `admin.marketing.search_seo.search_terms.store`.
pub async fn store(Valid(_form): Valid<SearchTermRequest>) -> laravel::Result<Json<Value>> {
    SEARCH_TERMS
        .create(&request_only(&["term", "redirect_url", "channel_id", "locale"]))
        .await?;

    Ok(message(
        "admin::app.marketing.search-seo.search-terms.index.create.success",
    ))
}

/// `admin.marketing.search_seo.search_terms.update`: the term to update comes as `id`.
pub async fn update(Valid(_form): Valid<SearchTermRequest>) -> laravel::Result<Json<Value>> {
    let id = input_id();

    SearchTerm::find_or_fail(id).await?;

    SEARCH_TERMS
        .update(
            &request_only(&["term", "results", "uses", "redirect_url", "channel_id", "locale"]),
            id,
        )
        .await?;

    Ok(message(
        "admin::app.marketing.search-seo.search-terms.index.edit.success",
    ))
}

/// `admin.marketing.search_seo.search_terms.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match SEARCH_TERMS.delete(id).await {
        Ok(()) => Ok(message("admin::app.marketing.search-seo.search-terms.index.edit.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans("admin::app.marketing.search-seo.search-terms.delete-failed", &[]),
        )),
    }
}

/// `admin.marketing.search_seo.search_terms.mass_delete`: deletes the listed terms that exist.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    let result: laravel::Result<()> = async {
        for id in form.indices {
            if SearchTerm::find(id).await?.is_some() {
                SEARCH_TERMS.delete(id).await?;
            }
        }

        Ok(())
    }
    .await;

    match result {
        Ok(()) => Ok(
            message("admin::app.marketing.search-seo.search-terms.index.datagrid.mass-delete-success").into_response(),
        ),
        Err(error) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            error.to_string(),
        )),
    }
}
