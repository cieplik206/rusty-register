//! `Webkul\Shop\Http\Controllers\Customer\GDPRController`: the customer's data requests, their
//! data as a page, and the cookie consent preferences.

use crate::support::views::composed as view;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel_pdf::dompdf::Pdf;
use serde_json::{Map, Value, json};

use super::super::input;
use super::signed_in_customer;
use crate::customer::events::{
    CustomerGdprRequestCreated, CustomerGdprRequestUpdated, GdprRequestCreated, GdprRequestCreating,
    GdprRequestUpdated, GdprRequestUpdating,
};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::validate;
use crate::models::customer::{Customer, CustomerAddress};
use crate::models::gdpr::GDPRDataRequest;
use crate::models::sales::Order;
use crate::shop::data_grids::gdpr_requests::GDPRRequestsDataGrid;
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// `shop.customers.account.gdpr.index`.
pub async fn index(session: Session, request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        let customer = signed_in_customer(&session).await?;

        return datagrid(GDPRRequestsDataGrid::data_grid(customer.id)).await;
    }

    Ok(view("shop.customers.account.gdpr.index", ()).into_response())
}

/// `shop.customers.account.gdpr.store`.
pub async fn store(session: Session, request: Request) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let input = input();

    validate(
        &input,
        &[
            ("type", "required|in:update,delete"),
            ("message", "required|string|max:500"),
        ],
    )
    .await?;

    GdprRequestCreating.dispatch().await?;

    let gdpr_request = create!(GDPRDataRequest {
        customer_id: customer.id,
        email: customer.email.clone().unwrap_or_default(),
        status: "pending",
        r#type: display(&input["type"]),
        message: display(&input["message"]),
    })
    .await?;

    GdprRequestCreated {
        request: gdpr_request.clone(),
        session: session.clone(),
    }
    .dispatch()
    .await?;

    CustomerGdprRequestCreated { request: gdpr_request }.dispatch().await?;

    let message = trans("shop::app.customers.account.gdpr.create-success", &[]);

    session.flash("success", message.clone());

    if request.ajax() {
        return Ok(Json(json!({ "message": message })).into_response());
    }

    Ok(routes::redirect("shop.customers.account.gdpr.index")?.into_response())
}

/// The `$param` the data views read: the customer, and their orders and addresses when they have
/// any.
async fn customer_param(customer: &Customer) -> laravel::Result<Value> {
    let orders = Order::query()
        .filter(Order::customer_id.eq(Some(customer.id)))
        .get()
        .await?;
    let addresses = CustomerAddress::query()
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .filter(CustomerAddress::customer_id.eq(Some(customer.id)))
        .get()
        .await?;

    let mut param = Map::new();
    param.insert("customerInformation".to_owned(), serde_json::to_value(customer)?);

    if !orders.is_empty() {
        param.insert("order".to_owned(), serde_json::to_value(orders)?);
    }

    // `htmlView` keeps the address collection, which `empty()` never finds empty.
    param.insert("address".to_owned(), serde_json::to_value(addresses)?);

    Ok(Value::Object(param))
}

/// `shop.customers.account.gdpr.pdf_view`.
pub async fn pdf_view(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;
    let mut param = customer_param(&customer).await?;

    // `pdfView` turns the addresses into an array, which `empty()` finds empty when there are none.
    if param["address"].as_array().is_some_and(Vec::is_empty)
        && let Some(param) = param.as_object_mut()
    {
        param.remove("address");
    }

    Pdf::load_view("shop.customers.account.gdpr.pdf", json!({ "param": param }))?
        .set_paper("a4", "portrait")
        .download("customerInfo.pdf")
}

/// `shop.customers.account.gdpr.html_view`.
pub async fn html_view(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    Ok(view(
        "shop.customers.account.gdpr.pdf",
        json!({ "param": customer_param(&customer).await? }),
    )
    .into_response())
}

/// `shop.customers.gdpr.cookie_consent`.
pub async fn cookie_consent() -> laravel::Result<Response> {
    Ok(view("shop.components.layouts.cookie.consent", ()).into_response())
}

/// `shop.customers.account.gdpr.revoke`.
pub async fn revoke(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let Some(mut gdpr_request) = GDPRDataRequest::query()
        .filter(GDPRDataRequest::id.eq(id))
        .filter(GDPRDataRequest::customer_id.eq(customer.id))
        .filter(GDPRDataRequest::status.eq("pending"))
        .first()
        .await?
    else {
        session.flash("error", trans("shop::app.customers.account.gdpr.revoke-failed", &[]));

        return Ok(routes::redirect("shop.customers.account.gdpr.index")?.into_response());
    };

    GdprRequestUpdating.dispatch().await?;

    update!(gdpr_request {
        status: "revoked",
        revoked_at: Some(laravel::now()),
    })
    .await?;

    GdprRequestUpdated {
        request: gdpr_request.clone(),
    }
    .dispatch()
    .await?;

    CustomerGdprRequestUpdated { request: gdpr_request }.dispatch().await?;

    session.flash(
        "success",
        trans("shop::app.customers.account.gdpr.revoked-successfully", &[]),
    );

    Ok(routes::redirect("shop.customers.account.gdpr.index")?.into_response())
}
