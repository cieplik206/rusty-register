//! Port of `Webkul\Admin\Http\Controllers\Marketing\Promotions\CartRuleCouponController`.

use laravel::prelude::*;
use serde_json::Value;

use crate::admin::data_grids::marketing::promotions::cart_rule_coupons::CartRuleCouponDataGrid;
use crate::cart_rule::cart_rules;
use crate::http::handlers::admin::catalog::MassDestroyRequest;
use crate::http::handlers::admin::marketing::message_with_status;
use crate::http::handlers::admin::settings::{datagrid, message, request_only};
use crate::models::cart_rule::CartRuleCoupon;
use crate::support::translator::trans;

/// The controller's `$this->validate(request(), [...])` of a coupon generation.
#[laravel::input]
#[validate(anyone)]
pub struct GenerateCouponsRequest {
    #[validate(required, min_value(1))]
    #[validate(invalid = "The :attribute field must be an integer.")]
    coupon_qty: Option<i64>,
    #[validate(required, min_value(10))]
    #[validate(invalid = "The :attribute field must be an integer.")]
    code_length: Option<i64>,
    #[validate(required)]
    code_format: Option<Value>,
}

/// `admin.marketing.promotions.cart_rules.coupons.index`: the rule's coupons grid.
pub async fn index(Params(id): Params<u32>) -> laravel::Result<Response> {
    datagrid(CartRuleCouponDataGrid::data_grid(id)).await
}

/// `admin.marketing.promotions.cart_rules.coupons.store`: generates the rule's coupons.
pub async fn store(Params(id): Params<u32>, Valid(_form): Valid<GenerateCouponsRequest>) -> laravel::Result<Response> {
    if id == 0 {
        return Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans(
                "admin::app.promotions.cart-rules-coupons.cart-rule-not-defined-error",
                &[],
            ),
        ));
    }

    cart_rules::generate_coupons(
        &request_only(&["coupon_qty", "code_length", "code_format", "code_prefix", "code_suffix"]),
        id,
    )
    .await?;

    Ok(Json(serde_json::json!({
        "message": trans(
            "admin::app.marketing.promotions.cart-rules-coupons.success",
            &[("name", "Cart rule coupons")],
        ),
    }))
    .into_response())
}

/// `admin.marketing.promotions.cart_rules.coupons.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match cart_rules::delete_coupon(id).await {
        Ok(()) => Ok(message("admin::app.marketing.promotions.cart-rules-coupons.delete-success").into_response()),
        Err(_) => Ok(message_with_status(
            StatusCode::BAD_REQUEST,
            trans(
                "admin::app.marketing.promotions.cart-rules-coupons.cart-rule-not-defined-error",
                &[],
            ),
        )),
    }
}

/// `admin.marketing.promotions.cart_rules.coupons.mass_delete`: deletes the listed coupons that
/// exist.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Json<Value>> {
    for id in form.indices {
        if CartRuleCoupon::find(id).await?.is_some() {
            cart_rules::delete_coupon(id).await?;
        }
    }

    Ok(message(
        "admin::app.marketing.promotions.cart-rules-coupons.mass-delete-success",
    ))
}
