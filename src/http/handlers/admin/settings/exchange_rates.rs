//! Port of `Webkul\Admin\Http\Controllers\Settings\ExchangeRateController`.

use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::json;

use super::{datagrid, message, request_only};
use crate::admin::data_grids::settings::exchange_rates::ExchangeRatesDataGrid;
use crate::events::{
    ExchangeRateCreated, ExchangeRateCreating, ExchangeRateDeleted, ExchangeRateDeleting, ExchangeRateUpdated,
    ExchangeRateUpdating,
};
use crate::models::core::{Currency, CurrencyExchangeRate};
use crate::support::core::repositories::exchange_rates;
use crate::support::core::{self, exchange};
use crate::support::routes;
use crate::support::translator::trans;

#[laravel::input]
pub struct StoreExchangeRate {
    #[validate(required, unique("currency_exchange_rates", "target_currency"))]
    target_currency: u32,
    #[validate(required)]
    rate: Decimal,
}

impl ValidatesRequest for StoreExchangeRate {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("target_currency", [not_base_currency()]))
    }
}

#[laravel::input]
pub struct UpdateExchangeRate {
    id: u32,
    #[validate(required)]
    target_currency: u32,
    #[validate(required)]
    rate: Decimal,
}

impl ValidatesRequest for UpdateExchangeRate {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field(
            "target_currency",
            (
                Rule::unique(CurrencyExchangeRate::target_currency).ignore(self.id),
                not_base_currency(),
            ),
        ))
    }
}

/// `not_in:{base currency id}`.
fn not_base_currency() -> Rule {
    let base = base_currency_id().map(|id| id.to_string()).unwrap_or_default();

    Rule::not_one_of([base])
}

/// `admin.settings.exchange_rates.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ExchangeRatesDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page(
        "admin.settings.exchange-rates.index",
        json!({ "currencies": other_currencies().await? }),
    )
    .into_response())
}

/// `admin.settings.exchange_rates.store`.
pub async fn store(Valid(_form): Valid<StoreExchangeRate>) -> laravel::Result<Json<serde_json::Value>> {
    ExchangeRateCreating.dispatch().await?;

    let exchange_rate = exchange_rates::create(&request_only(&["target_currency", "rate"])).await?;

    ExchangeRateCreated { exchange_rate }.dispatch().await?;

    Ok(message("admin::app.settings.exchange-rates.index.create-success"))
}

/// `admin.settings.exchange_rates.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<serde_json::Value>> {
    let currencies = other_currencies().await?;
    let exchange_rate = CurrencyExchangeRate::find_or_fail(id).await?;

    Ok(Json(json!({
        "data": {
            "currencies": currencies,
            "exchangeRate": exchange_rate,
        },
    })))
}

/// `admin.settings.exchange_rates.update`.
pub async fn update(Valid(form): Valid<UpdateExchangeRate>) -> laravel::Result<Json<serde_json::Value>> {
    ExchangeRateUpdating { id: form.id }.dispatch().await?;

    let exchange_rate = exchange_rates::update(&request_only(&["target_currency", "rate"]), form.id).await?;

    ExchangeRateUpdated { exchange_rate }.dispatch().await?;

    Ok(message("admin::app.settings.exchange-rates.index.update-success"))
}

/// `admin.settings.exchange_rates.update_rates`: the configured service's rates, with a generic
/// message when it fails.
pub async fn update_rates(session: Session) -> laravel::Result<Redirect> {
    match exchange::update_rates().await {
        Ok(()) => session.flash(
            "success",
            trans("admin::app.settings.exchange-rates.index.update-success", &[]),
        ),
        Err(error) => {
            tracing::error!("{error}");
            session.flash(
                "error",
                trans("admin::app.settings.exchange-rates.index.update-rates-error", &[]),
            );
        }
    }

    routes::redirect("admin.settings.exchange_rates.index")
}

/// `admin.settings.exchange_rates.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let deleted = async {
        CurrencyExchangeRate::find_or_fail(id).await?;

        ExchangeRateDeleting { id }.dispatch().await?;

        exchange_rates::delete(id).await?;

        ExchangeRateDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(message("admin::app.settings.exchange-rates.index.delete-success").into_response()),
        Err(error) => {
            tracing::error!("{error}");
            let body = json!({ "message": trans("admin::app.settings.exchange-rates.index.delete-error", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}

/// The currencies other than the base currency, with their exchange rates.
async fn other_currencies() -> laravel::Result<Vec<Currency>> {
    let mut query = Currency::query().with(Currency::exchange_rate);

    if let Some(base) = base_currency_id() {
        query = query.filter(Currency::id.ne(base));
    }

    query.get().await
}

fn base_currency_id() -> Option<u32> {
    core::try_current().and_then(|core| core.base_currency().map(|currency| currency.id))
}
