//! Port of `Webkul\Admin\Http\Controllers\Marketing\Promotions\CatalogRuleController` and its
//! `CatalogRuleRequest`.

use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::Value;

use super::{AfterOrEqualField, Numeric, PhpDate, form_data, request_all};
use crate::admin::data_grids::marketing::promotions::catalog_rules::CatalogRuleDataGrid;
use crate::catalog_rule::catalog_rules;
use crate::catalog_rule::events::CatalogRuleUpdating;
use crate::events::{CatalogRuleDeleting, CatalogRuleUpdated};
use crate::http::handlers::admin::marketing::message_with_status;
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::models::catalog_rule::CatalogRule;
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// Port of `Webkul\Admin\Http\Requests\CatalogRuleRequest`.
#[laravel::input]
pub struct CatalogRuleRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
    #[validate(required, min_items(1))]
    customer_groups: Option<Vec<Value>>,
    #[validate(PhpDate)]
    starts_from: Option<Value>,
    #[validate(PhpDate, AfterOrEqualField("starts_from"))]
    ends_till: Option<Value>,
    #[validate(required)]
    action_type: Option<Value>,
    #[validate(required, Numeric)]
    discount_amount: Option<Value>,
}

impl ValidatesRequest for CatalogRuleRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        if self
            .action_type
            .as_ref()
            .is_some_and(|action_type| display(action_type) == "by_percent")
        {
            return Ok(rules.field("discount_amount", [Rule::min_value(0), Rule::max_value(100)]));
        }

        Ok(rules)
    }
}

/// `admin.marketing.promotions.catalog_rules.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CatalogRuleDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.promotions.catalog-rules.index", ()).into_response())
}

/// `admin.marketing.promotions.catalog_rules.create`.
pub async fn create() -> laravel::Result<Response> {
    let data = form_data(catalog_rules::condition_attributes().await?).await?;

    Ok(crate::admin_ui::page("admin.marketing.promotions.catalog-rules.create", data).into_response())
}

/// `admin.marketing.promotions.catalog_rules.store`: `promotions.catalog_rule.create.after` runs
/// the listener `update.after` runs, which `CatalogRuleUpdated` announces.
pub async fn store(session: Session, Valid(_form): Valid<CatalogRuleRequest>) -> laravel::Result<Redirect> {
    let catalog_rule = catalog_rules::create(&request_all()).await?;

    CatalogRuleUpdated { catalog_rule }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.marketing.promotions.catalog-rules.create-success", &[]),
    );

    routes::redirect("admin.marketing.promotions.catalog_rules.index")
}

/// `admin.marketing.promotions.catalog_rules.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    CatalogRule::find_or_fail(id).await?;

    let mut data = form_data(catalog_rules::condition_attributes().await?).await?;
    data.insert("catalogRule".to_owned(), catalog_rules::view_data(id).await?);

    Ok(crate::admin_ui::page("admin.marketing.promotions.catalog-rules.edit", data).into_response())
}

/// `admin.marketing.promotions.catalog_rules.update`.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<CatalogRuleRequest>,
) -> laravel::Result<Redirect> {
    CatalogRule::find_or_fail(id).await?;

    CatalogRuleUpdating { catalog_rule_id: id }.dispatch().await?;

    let catalog_rule = catalog_rules::update(&request_all(), id).await?;

    CatalogRuleUpdated { catalog_rule }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.marketing.promotions.catalog-rules.update-success", &[]),
    );

    routes::redirect("admin.marketing.promotions.catalog_rules.index")
}

/// `admin.marketing.promotions.catalog_rules.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    CatalogRule::find_or_fail(id).await?;

    let result: laravel::Result<()> = async {
        CatalogRuleDeleting { catalog_rule_id: id }.dispatch().await?;

        catalog_rules::delete(id).await
    }
    .await;

    match result {
        Ok(()) => Ok(message("admin::app.marketing.promotions.catalog-rules.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans("admin::app.marketing.promotions.catalog-rules.delete-failed", &[]),
        )),
    }
}
