//! Port of `Webkul\Admin\Http\Controllers\Sales\RefundController`.

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use super::view_data;
use crate::admin::data_grids::sales::refunds::OrderRefundDataGrid;
use crate::checkout::float_or_zero;
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::{IsArray, Numeric};
use crate::models::sales::{Order, OrderItem, Refund};
use crate::sales::exceptions::InvalidRefundQuantity;
use crate::sales::refunds::{self, NewRefund, NewRefundItems, number};
use crate::support::core;
use crate::support::routes;
use crate::support::translator::trans;

/// `admin.sales.refunds.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(OrderRefundDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.refunds.index", json!({})).into_response())
}

#[laravel::input]
pub struct StoreRefund {}

impl ValidatesRequest for StoreRefund {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let order_id: u32 = request
            .current_route()
            .and_then(|route| route.param("order_id"))
            .and_then(|id| id.parse().ok())
            .unwrap_or_default();
        let order = Order::find_or_fail(order_id).await?;

        let max_shipping =
            float_or_zero(order.base_shipping_invoiced.as_ref()) - float_or_zero(order.base_shipping_refunded.as_ref());

        let mut rules = rules
            .field("refund.items", [Rule::custom(IsArray)])
            .keyed("refund.items")
            .each_value(
                "refund.items",
                (Rule::required(), Rule::custom(Numeric), Rule::min_value(0)),
            );

        if request_all()
            .get("refund")
            .and_then(|refund| refund.get("shipping"))
            .is_some()
        {
            rules = rules.field(
                "refund.shipping",
                (Rule::custom(Numeric), Rule::min_value(0), Rule::max_value(max_shipping)),
            );
        }

        Ok(rules)
    }
}

/// `admin.sales.refunds.store`.
pub async fn store(session: Session, Params(order_id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    let order = Order::find_or_fail(order_id).await?;

    if !order.can_refund().await? {
        session.flash("error", trans("admin::app.sales.refunds.create.creation-error", &[]));

        return Ok(Redirect::back());
    }

    request.validate::<StoreRefund>().await?;

    let mut refund = request_all().get("refund").cloned().unwrap_or_else(|| json!({}));

    if refund.get("shipping").is_none() {
        refund["shipping"] = json!(0);
    }

    let items: Vec<(String, Value)> = match &refund["items"] {
        Value::Object(items) => items.iter().map(|(id, qty)| (id.clone(), qty.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(id, qty)| (id.to_string(), qty.clone()))
            .collect(),
        _ => Vec::new(),
    };

    let owned: Vec<u32> = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .pluck(OrderItem::id)
        .await?;

    if !items
        .iter()
        .all(|(id, _)| id.parse::<u32>().is_ok_and(|id| owned.contains(&id)))
    {
        session.flash("error", trans("admin::app.sales.refunds.create.invalid-qty", &[]));

        return Ok(Redirect::back());
    }

    let totals = match refunds::order_items_refund_summary(&refund, order_id).await {
        Ok(totals) => totals,
        Err(error) if error.downcast_ref::<InvalidRefundQuantity>().is_some() => {
            session.flash("error", error.to_string());

            return Ok(Redirect::back());
        }
        Err(error) => return Err(error),
    };

    let adjustments_refunded: Vec<Option<laravel::numeric::Decimal>> = db::table("refunds")
        .filter(col("order_id").eq(order_id))
        .pluck("base_adjustment_refund")
        .await?;
    let adjustments_refunded: f64 = adjustments_refunded
        .iter()
        .map(|amount| float_or_zero(amount.as_ref()))
        .sum();

    let grand_total = number(&totals["grand_total"]["price"]);
    let max_refund_amount = grand_total - adjustments_refunded;

    let refund_amount = grand_total - number(&totals["shipping"]["price"])
        + number(&refund["shipping"])
        + number(&refund["adjustment_refund"])
        - number(&refund["adjustment_fee"]);

    if refund_amount == 0.0 {
        session.flash(
            "error",
            trans("admin::app.sales.refunds.create.invalid-refund-amount-error", &[]),
        );

        return Ok(Redirect::back());
    }

    if refund_amount > max_refund_amount {
        let amount = core::current().format_base_price(Some(max_refund_amount));

        session.flash(
            "error",
            trans(
                "admin::app.sales.refunds.create.refund-limit-error",
                &[("amount", amount.as_str())],
            ),
        );

        return Ok(Redirect::back());
    }

    refunds::create(NewRefund {
        order_id,
        refund: NewRefundItems {
            items: items
                .iter()
                .map(|(id, qty)| (id.parse().unwrap_or_default(), number(qty) as i32))
                .collect(),
            shipping: number(&refund["shipping"]),
            adjustment_refund: number(&refund["adjustment_refund"]),
            adjustment_fee: number(&refund["adjustment_fee"]),
        },
    })
    .await?;

    session.flash("success", trans("admin::app.sales.refunds.create.create-success", &[]));

    Ok(Redirect::to(routes::url(
        "admin.sales.orders.view",
        vec![order_id.into()],
    )?))
}

/// `admin.sales.refunds.update_totals`.
pub async fn update_totals(Params(order_id): Params<u32>) -> laravel::Result<Response> {
    match refunds::order_items_refund_summary(&Value::Object(request_all()), order_id).await {
        Ok(totals) => Ok(Json(totals).into_response()),
        Err(error) => Ok((StatusCode::BAD_REQUEST, Json(json!({ "message": error.to_string() }))).into_response()),
    }
}

/// `admin.sales.refunds.view`.
pub async fn show(Params(id): Params<u32>) -> laravel::Result<Response> {
    let refund = Refund::find_or_fail(id).await?;

    view_data::load_countries().await?;

    Ok(crate::admin_ui::page(
        "admin.sales.refunds.view",
        json!({ "refund": view_data::refund_data(&refund).await? }),
    )
    .into_response())
}
