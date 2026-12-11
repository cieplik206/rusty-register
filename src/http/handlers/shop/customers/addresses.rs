//! `Webkul\Shop\Http\Controllers\Customer\Account\AddressController`: the customer's address
//! book.

use crate::support::views::composed as view;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::input;
use super::signed_in_customer;
use crate::http::validation::validate;
use crate::models::customer::CustomerAddress;
use crate::product::data::is_empty;
use crate::support::core::{self, config::display, config::is_truthy};
use crate::support::routes;
use crate::support::translator::trans;
use crate::support::views::countries::share_countries;

/// `AddressRequest::rules`, the requirements as the store configures them.
pub async fn validate_address(input: &Value) -> laravel::Result<()> {
    let core = core::load().await?;
    let required = |field: &str| is_truthy(&core.config_data(&format!("customer.address.requirements.{field}")));

    let country = if required("country") { "required" } else { "nullable" };
    let state = format!(
        "{}|max:255|state_belongs_to_country:country",
        if required("state") { "required" } else { "nullable" }
    );
    let postcode = if required("postcode") {
        "required|max:255|postcode"
    } else {
        "max:255|postcode"
    };

    validate(
        input,
        &[
            ("company_name", "nullable|max:255"),
            ("first_name", "required|max:255"),
            ("last_name", "required|max:255"),
            ("address", "required|array|min:1|address_lines"),
            ("country", country),
            ("state", &state),
            ("city", "required|max:255|string"),
            ("postcode", postcode),
            ("phone", "required|max:255|phone_number"),
            ("vat_id", "max:255|vat_id:country"),
            ("email", "required|max:255"),
        ],
    )
    .await
}

/// `implode(PHP_EOL, array_filter($request->input('address')))`.
pub fn address_lines(input: &Value) -> String {
    match &input["address"] {
        Value::Array(lines) => lines
            .iter()
            .filter(|line| !is_empty(line))
            .map(display)
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(lines) => lines
            .values()
            .filter(|line| !is_empty(line))
            .map(display)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// `$request->input($key)` of an optional column.
fn optional(input: &Value, key: &str) -> Option<String> {
    match &input[key] {
        Value::Null => None,
        value => Some(display(value)),
    }
}

/// `shop.customers.account.addresses.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let addresses = CustomerAddress::query()
        .filter(CustomerAddress::customer_id.eq(Some(customer.id)))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .get()
        .await?;

    share_countries().await?;

    Ok(view(
        "shop.customers.account.addresses.index",
        json!({ "addresses": addresses }),
    )
    .into_response())
}

/// `shop.customers.account.addresses.create`.
pub async fn create() -> laravel::Result<Response> {
    share_countries().await?;

    Ok(view("shop.customers.account.addresses.create", ()).into_response())
}

/// `shop.customers.account.addresses.store`.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate_address(&input).await?;

    let customer = signed_in_customer(&session).await?;

    let default_address = !is_empty(&input["default_address"]);

    if default_address {
        update!(CustomerAddress::query()
            .filter(CustomerAddress::customer_id.eq(Some(customer.id)))
            .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
            .filter(CustomerAddress::default_address.eq(true)) {
            default_address: false,
        })
        .await?;
    }

    create!(CustomerAddress {
        address_type: CustomerAddress::ADDRESS_TYPE,
        customer_id: Some(customer.id),
        company_name: optional(&input, "company_name"),
        first_name: display(&input["first_name"]),
        last_name: display(&input["last_name"]),
        vat_id: optional(&input, "vat_id"),
        address: address_lines(&input),
        country: optional(&input, "country"),
        state: optional(&input, "state"),
        city: display(&input["city"]),
        postcode: optional(&input, "postcode"),
        phone: optional(&input, "phone"),
        email: optional(&input, "email"),
        default_address: default_address,
    })
    .await?;

    session.flash(
        "success",
        trans("shop::app.customers.account.addresses.index.create-success", &[]),
    );

    Ok(routes::redirect("shop.customers.account.addresses.index")?.into_response())
}

/// The customer's own address with the id.
async fn address_of_customer(customer_id: u32, id: u32) -> laravel::Result<Option<CustomerAddress>> {
    CustomerAddress::query()
        .filter(CustomerAddress::id.eq(id))
        .filter(CustomerAddress::customer_id.eq(Some(customer_id)))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .first()
        .await
}

/// `shop.customers.account.addresses.edit`.
pub async fn edit(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let Some(address) = address_of_customer(customer.id, id).await? else {
        return Err(laravel::abort(404));
    };

    share_countries().await?;

    Ok(view("shop.customers.account.addresses.edit", json!({ "address": address })).into_response())
}

/// `shop.customers.account.addresses.update`.
pub async fn update(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let input = input();

    validate_address(&input).await?;

    let customer = signed_in_customer(&session).await?;

    let Some(mut address) = address_of_customer(customer.id, id).await? else {
        session.flash(
            "warning",
            trans("shop::app.customers.account.addresses.index.security-warning", &[]),
        );

        return Ok(routes::redirect("shop.customers.account.addresses.index")?.into_response());
    };

    update!(address {
        customer_id: Some(customer.id),
        company_name: optional(&input, "company_name"),
        first_name: display(&input["first_name"]),
        last_name: display(&input["last_name"]),
        vat_id: optional(&input, "vat_id"),
        address: address_lines(&input),
        country: optional(&input, "country"),
        state: optional(&input, "state"),
        city: display(&input["city"]),
        postcode: optional(&input, "postcode"),
        phone: optional(&input, "phone"),
        email: optional(&input, "email"),
    })
    .await?;

    session.flash(
        "success",
        trans("shop::app.customers.account.addresses.index.edit-success", &[]),
    );

    Ok(routes::redirect("shop.customers.account.addresses.index")?.into_response())
}

/// `shop.customers.account.addresses.update.default`: the address becomes the default one.
pub async fn make_default(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let default_address = CustomerAddress::query()
        .filter(CustomerAddress::customer_id.eq(Some(customer.id)))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .filter(CustomerAddress::default_address.eq(true))
        .first()
        .await?;

    let address_to_set_default = address_of_customer(customer.id, id).await?;

    if let Some(mut default_address) = default_address.filter(|address| address.id != id) {
        update!(default_address { default_address: false }).await?;
    }

    match address_to_set_default {
        Some(mut address) => {
            update!(address { default_address: true }).await?;
        }
        None => {
            session.flash(
                "success",
                trans("shop::app.customers.account.addresses.index.default-delete", &[]),
            );
        }
    }

    Ok(Redirect::back().into_response())
}

/// `shop.customers.account.addresses.delete`.
pub async fn destroy(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    if address_of_customer(customer.id, id).await?.is_none() {
        return Err(laravel::abort(404));
    }

    CustomerAddress::query()
        .filter(CustomerAddress::id.eq(id))
        .delete()
        .await?;

    session.flash(
        "success",
        trans("shop::app.customers.account.addresses.index.delete-success", &[]),
    );

    Ok(routes::redirect("shop.customers.account.addresses.index")?.into_response())
}
