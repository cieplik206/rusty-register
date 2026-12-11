//! Port of `Webkul\Admin\Http\Controllers\Marketing\Promotions\CartRuleController` and its
//! `CartRuleRequest`.

use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::Value;

use super::{AfterOrEqualField, Numeric, PhpDate, RequiredIfLoose, form_data, request_all};
use crate::admin::data_grids::marketing::promotions::cart_rules::CartRuleDataGrid;
use crate::cart_rule::cart_rules;
use crate::http::handlers::admin::marketing::{input, message_with_status, route_id};
use crate::http::handlers::admin::settings::{datagrid, message};
use crate::models::cart_rule::{CartRule, CartRuleCoupon};
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// Port of `Webkul\Admin\Http\Requests\CartRuleRequest`.
#[laravel::input]
pub struct CartRuleRequest {
    #[validate(required, max_length(255))]
    name: Option<String>,
    #[validate(required, min_items(1))]
    channels: Option<Vec<Value>>,
    #[validate(required, min_items(1))]
    customer_groups: Option<Vec<Value>>,
    #[validate(required)]
    coupon_type: Option<Value>,
    #[validate(RequiredIfLoose { other: "coupon_type", values: &["==", "1"] })]
    use_auto_generation: Option<Value>,
    #[validate(PhpDate)]
    starts_from: Option<Value>,
    #[validate(PhpDate, AfterOrEqualField("starts_from"))]
    ends_till: Option<Value>,
    #[validate(required)]
    action_type: Option<Value>,
    #[validate(required, Numeric)]
    discount_amount: Option<Value>,
    coupon_code: Option<Value>,
}

impl ValidatesRequest for CartRuleRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, mut rules: Rules) -> laravel::Result<Rules> {
        // `request('id')` reads the body, then the route's `{id}`.
        let id = match input("id") {
            Value::Null => route_id(request).map(Value::from).unwrap_or(Value::Null),
            id => id,
        };

        if !crate::support::core::config::is_truthy(&id) {
            rules = rules.field(
                "coupon_code",
                (
                    Rule::custom(RequiredIfLoose {
                        other: "use_auto_generation",
                        values: &["==", "0"],
                    }),
                    Rule::custom(crate::http::validation::MaxText(255)),
                    Rule::unique(CartRuleCoupon::code),
                ),
            );
        }

        if self
            .action_type
            .as_ref()
            .is_some_and(|action_type| display(action_type) == "by_percent")
        {
            rules = rules.field("discount_amount", [Rule::min_value(0), Rule::max_value(100)]);
        }

        Ok(rules)
    }
}

/// `admin.marketing.promotions.cart_rules.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(CartRuleDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.marketing.promotions.cart-rules.index", ()).into_response())
}

/// `admin.marketing.promotions.cart_rules.create`.
pub async fn create() -> laravel::Result<Response> {
    let data = form_data(cart_rules::condition_attributes().await?).await?;

    Ok(crate::admin_ui::page("admin.marketing.promotions.cart-rules.create", data).into_response())
}

/// The edit page of a cart rule.
async fn edit_page(id: u32) -> laravel::Result<Response> {
    let mut data = form_data(cart_rules::condition_attributes().await?).await?;
    data.insert("cartRule".to_owned(), cart_rules::view_data(id).await?);

    Ok(crate::admin_ui::page("admin.marketing.promotions.cart-rules.edit", data).into_response())
}

/// `admin.marketing.promotions.cart_rules.copy`: an inactive copy of the rule, on its edit page.
pub async fn copy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let copy_id = cart_rules::copy(id).await?;

    edit_page(copy_id).await
}

/// `admin.marketing.promotions.cart_rules.store`.
pub async fn store(session: Session, Valid(_form): Valid<CartRuleRequest>) -> laravel::Result<Redirect> {
    cart_rules::create(&request_all()).await?;

    session.flash(
        "success",
        trans("admin::app.marketing.promotions.cart-rules.create.create-success", &[]),
    );

    routes::redirect("admin.marketing.promotions.cart_rules.index")
}

/// `admin.marketing.promotions.cart_rules.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    CartRule::find_or_fail(id).await?;

    edit_page(id).await
}

/// The controller's own `coupon_code` check for a rule with a coupon: required unless the codes
/// are generated, at most 255 characters, and no coupon's but the primary one's. Its first error.
async fn coupon_code_error(cart_rule_id: u32) -> laravel::Result<Option<String>> {
    let core = crate::support::core::current();
    let request_input = &core.request().input;

    let use_auto_generation = match request_input.get("use_auto_generation") {
        Some(Value::Number(number)) => Some(number.to_string()),
        Some(Value::String(text)) => Some(text.clone()),
        _ => None,
    };
    let code_is_blank = match request_input.get("coupon_code") {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(Value::Array(items)) => items.is_empty(),
        Some(_) => false,
    };

    let required = RequiredIfLoose {
        other: "use_auto_generation",
        values: &["==", "0"],
    };

    let attribute = "coupon code";

    if required.applies(use_auto_generation) && code_is_blank {
        let value = request_input
            .get("use_auto_generation")
            .map(display)
            .unwrap_or_default();

        return Ok(Some(
            trans("validation.required_if", &[])
                .replace(":attribute", attribute)
                .replace(":other", "use auto generation")
                .replace(":value", &value),
        ));
    }

    let Some(code) = request_input.get("coupon_code").filter(|code| !code.is_null()) else {
        return Ok(None);
    };
    let code = display(code);

    if code.chars().count() > 255 {
        return Ok(Some(
            trans("validation.max.string", &[("max", "255")]).replace(":attribute", attribute),
        ));
    }

    let primary = CartRuleCoupon::query()
        .filter(CartRuleCoupon::cart_rule_id.eq(cart_rule_id))
        .filter(CartRuleCoupon::is_primary.eq(true))
        .first()
        .await?;

    let mut taken = CartRuleCoupon::query().filter(CartRuleCoupon::code.eq(code));
    if let Some(primary) = primary {
        taken = taken.filter(CartRuleCoupon::id.ne(primary.id));
    }

    if taken.exists().await? {
        return Ok(Some(trans("validation.unique", &[]).replace(":attribute", attribute)));
    }

    Ok(None)
}

/// `admin.marketing.promotions.cart_rules.update`. A failing `coupon_code` check is flashed as an
/// error and sends the admin back, as the controller catches its `ValidationException`.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<CartRuleRequest>,
) -> laravel::Result<Response> {
    let cart_rule = CartRule::find_or_fail(id).await?;

    if cart_rule.coupon_type != 0
        && let Some(error) = coupon_code_error(id).await?
    {
        session.flash("error", error);

        return Ok(Redirect::back().into_response());
    }

    cart_rules::update(&request_all(), id).await?;

    session.flash(
        "success",
        trans("admin::app.marketing.promotions.cart-rules.edit.update-success", &[]),
    );

    Ok(routes::redirect("admin.marketing.promotions.cart_rules.index")?.into_response())
}

/// `admin.marketing.promotions.cart_rules.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    CartRule::find_or_fail(id).await?;

    match cart_rules::delete(id).await {
        Ok(()) => Ok(message("admin::app.marketing.promotions.cart-rules.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans("admin::app.marketing.promotions.cart-rules.delete-failed", &[]),
        )),
    }
}
