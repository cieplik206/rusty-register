//! Port of `Webkul\Admin\Http\Controllers\Marketing\SearchSEO\SearchSynonymController`.

use laravel::prelude::*;
use serde_json::Value;

use crate::admin::data_grids::marketing::search_seo::search_synonyms::SearchSynonymDataGrid;
use crate::http::handlers::admin::catalog::MassDestroyRequest;
use crate::http::handlers::admin::marketing::{input_id, message_with_status};
use crate::http::handlers::admin::settings::{datagrid, message, request_only};
use crate::marketing::SEARCH_SYNONYMS;
use crate::models::marketing::SearchSynonym;
use crate::support::translator::trans;

/// The rules `store` and `update` share.
#[laravel::input]
#[validate(anyone)]
pub struct SearchSynonymRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required)]
    terms: Option<Value>,
}

/// `admin.marketing.search_seo.search_synonyms.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(SearchSynonymDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.search-seo.search-synonyms.index", ()).into_response())
}

/// `admin.marketing.search_seo.search_synonyms.store`.
pub async fn store(Valid(_form): Valid<SearchSynonymRequest>) -> laravel::Result<Json<Value>> {
    SEARCH_SYNONYMS.create(&request_only(&["name", "terms"])).await?;

    Ok(message(
        "admin::app.marketing.search-seo.search-synonyms.index.create.success",
    ))
}

/// `admin.marketing.search_seo.search_synonyms.update`: the synonym to update comes as `id`.
pub async fn update(Valid(_form): Valid<SearchSynonymRequest>) -> laravel::Result<Json<Value>> {
    let id = input_id();

    SearchSynonym::find_or_fail(id).await?;

    SEARCH_SYNONYMS.update(&request_only(&["name", "terms"]), id).await?;

    Ok(message(
        "admin::app.marketing.search-seo.search-synonyms.index.edit.success",
    ))
}

/// `admin.marketing.search_seo.search_synonyms.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match SEARCH_SYNONYMS.delete(id).await {
        Ok(()) => {
            Ok(message("admin::app.marketing.search-seo.search-synonyms.index.edit.delete-success").into_response())
        }
        Err(_) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            trans("admin::app.marketing.search-seo.search-synonyms.delete-failed", &[]),
        )),
    }
}

/// `admin.marketing.search_seo.search_synonyms.mass_delete`: deletes the listed synonyms that
/// exist.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    let result: laravel::Result<()> = async {
        for id in form.indices {
            if SearchSynonym::find(id).await?.is_some() {
                SEARCH_SYNONYMS.delete(id).await?;
            }
        }

        Ok(())
    }
    .await;

    match result {
        Ok(()) => Ok(
            message("admin::app.marketing.search-seo.search-synonyms.index.datagrid.mass-delete-success")
                .into_response(),
        ),
        Err(error) => Ok(message_with_status(
            StatusCode::INTERNAL_SERVER_ERROR,
            error.to_string(),
        )),
    }
}
