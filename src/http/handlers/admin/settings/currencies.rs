//! Port of `Webkul\Admin\Http\Controllers\Settings\CurrencyController`.

use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::currencies::CurrencyDataGrid;
use crate::events::{CurrencyCreated, CurrencyCreating, CurrencyUpdated, CurrencyUpdating};
use crate::http::validation::forget_blank_fields;
use crate::models::core::Currency;
use crate::support::core::repositories::currencies;
use crate::support::core::rules::Code;
use crate::support::translator::trans;

/// `CurrencyPositionEnum`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyPosition {
    Left,
    LeftWithSpace,
    Right,
    RightWithSpace,
}

/// The columns `store` and `update` take from the request.
const FORMAT: [&str; 6] = [
    "symbol",
    "decimal",
    "group_separator",
    "decimal_separator",
    "currency_position",
    "name",
];

#[laravel::input]
#[validate(anyone)]
pub struct StoreCurrency {
    #[validate(required, min_length(3), max_length(3), unique("currencies", "code"), Code)]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(regex(r#"\A[^<>"'`&]*\z"#))]
    symbol: Option<String>,
    #[validate(between(0, 9), invalid = "The :attribute field must be an integer.")]
    decimal: Option<i64>,
    #[validate(regex(r"\A[,.' ]\z"))]
    group_separator: Option<String>,
    #[validate(regex(r"\A[,.]+\z"))]
    decimal_separator: Option<String>,
    #[validate(invalid = "The selected :attribute is invalid.")]
    currency_position: Option<CurrencyPosition>,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateCurrency {
    id: u32,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(regex(r#"\A[^<>"'`&]*\z"#))]
    symbol: Option<String>,
    #[validate(between(0, 9), invalid = "The :attribute field must be an integer.")]
    decimal: Option<i64>,
    #[validate(regex(r"\A[,.' ]\z"))]
    group_separator: Option<String>,
    #[validate(regex(r"\A[,.]+\z"))]
    decimal_separator: Option<String>,
    #[validate(invalid = "The selected :attribute is invalid.")]
    currency_position: Option<CurrencyPosition>,
}

/// `admin.settings.currencies.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CurrencyDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page(
        "admin.settings.currencies.index",
        json!({ "currencyPositions": currency_position_options() }),
    )
    .into_response())
}

/// The format fields a form may leave empty that decode as a number or a position.
const BLANK_FIELDS: [&str; 2] = ["decimal", "currency_position"];

/// `admin.settings.currencies.store`.
pub async fn store(mut request: Request) -> laravel::Result<Json<serde_json::Value>> {
    forget_blank_fields(&mut request, &BLANK_FIELDS);
    request.validate::<StoreCurrency>().await?;

    CurrencyCreating.dispatch().await?;

    let mut columns = vec!["code"];
    columns.extend(FORMAT);
    let currency = currencies::create(&request_only(&columns)).await?;

    CurrencyCreated { currency }.dispatch().await?;

    Ok(message("admin::app.settings.currencies.index.create-success"))
}

/// `admin.settings.currencies.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<Currency>> {
    Ok(Json(Currency::find_or_fail(id).await?))
}

/// `admin.settings.currencies.update`.
pub async fn update(mut request: Request) -> laravel::Result<Json<serde_json::Value>> {
    forget_blank_fields(&mut request, &BLANK_FIELDS);
    let form: UpdateCurrency = request.validate().await?;

    CurrencyUpdating { id: form.id }.dispatch().await?;

    let currency = currencies::update(&request_only(&FORMAT), form.id).await?;

    CurrencyUpdated { currency }.dispatch().await?;

    Ok(message("admin::app.settings.currencies.index.update-success"))
}

/// `admin.settings.currencies.delete`: the last currency is never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Currency::find_or_fail(id).await?;

    if Currency::query().count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.currencies.index.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    match currencies::delete(id).await {
        Ok(_) => Ok(message("admin::app.settings.currencies.index.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");
            let body = json!({ "message": trans("admin::app.settings.currencies.index.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}

/// `admin.settings.currencies.mass_delete`: Bagisto routes it to `CurrencyController::massDestroy`,
/// which the controller does not define, so the request fails as Laravel's `Controller::__call`
/// makes it fail.
pub async fn mass_destroy() -> laravel::Result<Response> {
    Err(laravel::Error::msg(
        "Method Webkul\\Admin\\Http\\Controllers\\Settings\\CurrencyController::massDestroy does not exist.",
    ))
}

/// `CurrencyPositionEnum::options()`.
fn currency_position_options() -> serde_json::Value {
    json!({
        "left": trans("core::app.currency-position.options.left", &[]),
        "left_with_space": trans("core::app.currency-position.options.left-with-space", &[]),
        "right": trans("core::app.currency-position.options.right", &[]),
        "right_with_space": trans("core::app.currency-position.options.right-with-space", &[]),
    })
}
