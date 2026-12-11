//! Ports of `Webkul\Admin\Http\Controllers\Settings\Tax\TaxCategoryController` and
//! `TaxRateController`.

use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::taxes::{TaxCategoryDataGrid, TaxRateDataGrid};
use crate::events::{
    TaxCategoryCreated, TaxCategoryCreating, TaxCategoryDeleted, TaxCategoryDeleting, TaxCategoryUpdated,
    TaxCategoryUpdating, TaxRateCreated, TaxRateCreating, TaxRateDeleted, TaxRateDeleting, TaxRateUpdated,
    TaxRateUpdating,
};
use crate::models::tax::{TaxCategory, TaxRate};
use crate::support::translator::trans;
use crate::support::{core, routes};
use crate::tax::repositories;

#[laravel::input]
#[validate(anyone)]
pub struct StoreTaxCategory {
    #[validate(required, max_length(255), unique(TaxCategory::code))]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required)]
    description: String,
    #[validate(required)]
    taxrates: Vec<Value>,
}

#[laravel::input]
pub struct UpdateTaxCategory {
    id: u32,
    #[validate(required, max_length(255))]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required)]
    description: String,
    #[validate(required)]
    taxrates: Vec<Value>,
}

impl ValidatesRequest for UpdateTaxCategory {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("code", [Rule::unique(TaxCategory::code).ignore(self.id)]))
    }
}

/// `TaxRateRequest`.
#[laravel::input]
pub struct TaxRateRequest {
    is_zip: Option<Value>,
    #[validate(max_length(255))]
    zip_code: Option<String>,
    #[validate(required_with(is_zip), max_length(255))]
    zip_from: Option<String>,
    #[validate(required_with(is_zip, zip_from), max_length(255))]
    zip_to: Option<String>,
    #[validate(required)]
    country: String,
    #[validate(required, min_value(0), max_value(100))]
    tax_rate: Decimal,
    #[validate(required, max_length(255))]
    identifier: String,
}

impl ValidatesRequest for TaxRateRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok());

        let unique = Rule::unique(TaxRate::identifier);

        Ok(rules.field(
            "identifier",
            [match id {
                Some(id) => unique.ignore(id),
                None => unique,
            }],
        ))
    }
}

const TAX_CATEGORY_FIELDS: [&str; 4] = ["code", "name", "description", "taxrates"];

const TAX_RATE_FIELDS: [&str; 8] = [
    "identifier",
    "country",
    "state",
    "tax_rate",
    "zip_code",
    "is_zip",
    "zip_from",
    "zip_to",
];

/// `admin.settings.taxes.categories.index`.
pub async fn categories_index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(TaxCategoryDataGrid::data_grid()).await;
    }

    let tax_rates = TaxRate::query().get().await?;

    Ok(crate::admin_ui::page(
        "admin.settings.taxes.categories.index",
        json!({ "taxRates": tax_rates }),
    )
    .into_response())
}

/// `admin.settings.taxes.categories.store`.
pub async fn categories_store(Valid(_form): Valid<StoreTaxCategory>) -> laravel::Result<Json<Value>> {
    TaxCategoryCreating.dispatch().await?;

    let data = request_only(&TAX_CATEGORY_FIELDS);

    let tax_category = repositories::create_tax_category(&data).await?;
    repositories::sync_tax_rates(&tax_category, &data["taxrates"]).await?;

    TaxCategoryCreated { tax_category }.dispatch().await?;

    Ok(message("admin::app.settings.taxes.categories.index.create-success"))
}

/// `admin.settings.taxes.categories.edit`: `TaxCategoryResource`.
pub async fn categories_edit(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let tax_category = TaxCategory::find_or_fail(id).await?;

    let tax_rates: Vec<u32> = laravel::db::table("tax_categories_tax_rates")
        .select(["tax_rate_id"])
        .filter(laravel::db::col("tax_category_id").eq(id))
        .get::<(u32,)>()
        .await?
        .into_iter()
        .map(|(tax_rate,)| tax_rate)
        .collect();

    Ok(Json(json!({
        "data": {
            "id": tax_category.id,
            "code": tax_category.code,
            "name": tax_category.name,
            "description": tax_category.description,
            "tax_rates": tax_rates,
        },
    })))
}

/// `admin.settings.taxes.categories.update`.
pub async fn categories_update(Valid(form): Valid<UpdateTaxCategory>) -> laravel::Result<Json<Value>> {
    TaxCategoryUpdating { id: form.id }.dispatch().await?;

    let data = request_only(&TAX_CATEGORY_FIELDS);

    let tax_category = repositories::update_tax_category(&data, form.id).await?;
    repositories::sync_tax_rates(&tax_category, &data["taxrates"]).await?;

    TaxCategoryUpdated { tax_category }.dispatch().await?;

    Ok(message("admin::app.settings.taxes.categories.index.update-success"))
}

/// `admin.settings.taxes.categories.delete`.
pub async fn categories_destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let deleted = async {
        let tax_category = TaxCategory::find_or_fail(id).await?;

        TaxCategoryDeleting { id }.dispatch().await?;

        tax_category.delete().await?;

        TaxCategoryDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.taxes.categories.index.delete-success").into_response()),
        Err(_) => {
            let body = json!({ "message": trans("admin::app.settings.taxes.categories.index.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}

/// `admin.settings.taxes.rates.index`.
pub async fn rates_index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(TaxRateDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.taxes.rates.index", ()).into_response())
}

/// `admin.settings.taxes.rates.create`.
pub async fn rates_create(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(TaxRateDataGrid::data_grid()).await;
    }

    core::current().load_countries().await?;

    Ok(crate::admin_ui::page("admin.settings.taxes.rates.create", ()).into_response())
}

/// `admin.settings.taxes.rates.store`.
pub async fn rates_store(session: Session, Valid(_form): Valid<TaxRateRequest>) -> laravel::Result<Redirect> {
    TaxRateCreating.dispatch().await?;

    let tax_rate = repositories::create_tax_rate(&request_only(&TAX_RATE_FIELDS)).await?;

    TaxRateCreated { tax_rate }.dispatch().await?;

    session.flash("success", trans("admin::app.settings.taxes.rates.create-success", &[]));

    routes::redirect("admin.settings.taxes.rates.index")
}

/// `admin.settings.taxes.rates.edit`.
pub async fn rates_edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let tax_rate = TaxRate::find_or_fail(id).await?;

    core::current().load_countries().await?;

    Ok(crate::admin_ui::page("admin.settings.taxes.rates.edit", json!({ "taxRate": tax_rate })).into_response())
}

/// `admin.settings.taxes.rates.update`.
pub async fn rates_update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<TaxRateRequest>,
) -> laravel::Result<Redirect> {
    TaxRateUpdating { id }.dispatch().await?;

    let tax_rate = repositories::update_tax_rate(&request_only(&TAX_RATE_FIELDS), id).await?;

    TaxRateUpdated { tax_rate }.dispatch().await?;

    session.flash("success", trans("admin::app.settings.taxes.rates.update-success", &[]));

    routes::redirect("admin.settings.taxes.rates.index")
}

/// `admin.settings.taxes.rates.delete`.
pub async fn rates_destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let deleted = async {
        TaxRateDeleting { id }.dispatch().await?;

        repositories::delete_tax_rate(id).await?;

        TaxRateDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.taxes.rates.delete-success").into_response()),
        Err(_) => {
            let body = json!({ "message": trans("admin::app.settings.taxes.rates.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
