//! `Webkul\Shop\Http\Controllers\API\AddressController`: the signed-in customer's address book as
//! the checkout reads and fills it.

use laravel::db::{self, Values, col};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::super::{input, int, json_resource};
use crate::customer::events::{
    CustomerAddressCreated, CustomerAddressCreating, CustomerAddressUpdated, CustomerAddressUpdating,
};
use crate::http::handlers::shop::customers::addresses::{address_lines, validate_address};
use crate::http::handlers::shop::customers::signed_in_customer;
use crate::models::customer::CustomerAddress;
use crate::product::data::is_empty;
use crate::support::core::config::display;
use crate::support::translator::trans;

/// The columns `$request->only([...])` takes of the address form.
const FIELDS: [&str; 12] = [
    "company_name",
    "first_name",
    "last_name",
    "vat_id",
    "address",
    "country",
    "state",
    "city",
    "postcode",
    "phone",
    "default_address",
    "email",
];

/// Port of `Webkul\Shop\Http\Resources\AddressResource::toArray` for a customer's address.
fn address_resource(address: &CustomerAddress) -> Value {
    json!({
        "id": address.id,
        "address_type": address.address_type,
        "parent_address_id": address.parent_address_id,
        "customer_id": address.customer_id,
        "cart_id": address.cart_id,
        "order_id": address.order_id,
        "first_name": address.first_name,
        "last_name": address.last_name,
        "gender": address.gender,
        "company_name": address.company_name,
        "address": address.address.split('\n').collect::<Vec<_>>(),
        "city": address.city,
        "state": address.state,
        "country": address.country,
        "postcode": address.postcode,
        "email": address.email,
        "phone": address.phone,
        "vat_id": address.vat_id,
        "default_address": address.default_address,
        "use_for_shipping": address.use_for_shipping,
        "additional": address.additional,
    })
}

/// `$request->input($key)` of a text column.
fn text(input: &Value, key: &str) -> Option<String> {
    match &input[key] {
        Value::Null => None,
        value => Some(display(value)),
    }
}

/// `shop.api.customers.account.addresses.index`.
pub async fn index(session: Session) -> laravel::Result<Response> {
    let customer = signed_in_customer(&session).await?;

    let addresses = CustomerAddress::query()
        .filter(CustomerAddress::customer_id.eq(Some(customer.id)))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .order_by(CustomerAddress::id)
        .get()
        .await?;

    Ok(json_resource(json!(
        addresses.iter().map(address_resource).collect::<Vec<_>>()
    )))
}

/// `shop.api.customers.account.addresses.store`: a new address in the book, the default one when
/// asked.
pub async fn store(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate_address(&input).await?;

    let customer = signed_in_customer(&session).await?;

    CustomerAddressCreating.dispatch().await?;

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

    let address = create!(CustomerAddress {
        address_type: CustomerAddress::ADDRESS_TYPE,
        customer_id: Some(customer.id),
        company_name: text(&input, "company_name"),
        first_name: display(&input["first_name"]),
        last_name: display(&input["last_name"]),
        vat_id: text(&input, "vat_id"),
        address: address_lines(&input),
        country: text(&input, "country"),
        state: text(&input, "state"),
        city: display(&input["city"]),
        postcode: text(&input, "postcode"),
        phone: text(&input, "phone"),
        email: text(&input, "email"),
        default_address: default_address,
    })
    .await?;

    CustomerAddressCreated {
        address: address.clone(),
    }
    .dispatch()
    .await?;

    Ok(json_resource(json!({
        "data": address_resource(&address),
        "message": trans("shop::app.customers.account.addresses.index.create-success", &[]),
    })))
}

/// `shop.api.customers.account.addresses.update`: the customer's own address of the form's `id`
/// updated with the fields the form carries.
pub async fn update(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate_address(&input).await?;

    let customer = signed_in_customer(&session).await?;

    let id = match &input["id"] {
        Value::Null => None,
        id => u32::try_from(int(id)).ok(),
    };

    let address = match id {
        Some(id) => {
            CustomerAddress::query()
                .filter(CustomerAddress::id.eq(id))
                .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
                .first()
                .await?
        }
        None => None,
    };

    let Some(address) = address else {
        return Err(laravel::abort(404));
    };

    if address.customer_id != Some(customer.id) {
        return Err(laravel::abort(403));
    }

    CustomerAddressUpdating { id: Some(address.id) }.dispatch().await?;

    let mut values = Values::new();
    for field in FIELDS {
        if field == "address" || input.get(field).is_none() {
            continue;
        }

        values = match field {
            "default_address" => values.set(field, !is_empty(&input[field])),
            _ => values.set(field, text(&input, field)),
        };
    }
    values = values
        .set("customer_id", customer.id)
        .set("address", address_lines(&input))
        .set("updated_at", laravel::now().timestamp());

    db::table("addresses")
        .filter(col("id").eq(address.id))
        .update(values)
        .await?;

    let address = CustomerAddress::find_or_fail(address.id).await?;

    CustomerAddressUpdated {
        address: address.clone(),
    }
    .dispatch()
    .await?;

    Ok(json_resource(json!({
        "data": address_resource(&address),
        "message": trans("shop::app.customers.account.addresses.index.update-success", &[]),
    })))
}
