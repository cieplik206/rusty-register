//! Port of `Webkul\Admin\Http\Controllers\Customers\AddressController`.

use laravel::db::{self, Values, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use crate::http::handlers::admin::catalog::request_all;
use crate::models::customer::{Customer, CustomerAddress};
use crate::support::core::config::display;
use crate::support::core::repositories::fill;
use crate::support::core::rules::{AddressLines, PhoneNumber, PostCode, StateBelongsToCountry, VatIdRule};
use crate::support::routes;
use crate::support::translator::trans;

/// The columns of an address the request sets, `address` aside.
const FILLABLE: &[&str] = &[
    "company_name",
    "vat_id",
    "first_name",
    "last_name",
    "city",
    "country",
    "state",
    "postcode",
    "phone",
    "email",
    "default_address",
];

/// `Webkul\Admin\Http\Requests\AddressRequest`.
#[laravel::input]
pub struct AddressRequest {
    #[validate(max_length(255))]
    company_name: Option<String>,
    #[validate(required, max_length(255))]
    first_name: String,
    #[validate(required, max_length(255))]
    last_name: String,
    #[validate(required, min_items(1), AddressLines)]
    address: Vec<Option<String>>,
    #[validate(required)]
    country: String,
    #[validate(required, max_length(255))]
    state: String,
    #[validate(required, max_length(255))]
    city: String,
    #[validate(required, max_length(255), PostCode)]
    postcode: String,
    #[validate(required, max_length(255), PhoneNumber)]
    phone: String,
    #[validate(max_length(255))]
    vat_id: Option<String>,
    #[validate(required, max_length(255))]
    email: String,
    #[validate(one_of(["0", "1"]))]
    default_address: Option<Value>,
}

impl ValidatesRequest for AddressRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let country = request_all().get("country").cloned().unwrap_or(Value::Null);

        Ok(rules
            .field("state", [Rule::custom(StateBelongsToCountry::new(country.clone()))])
            .field("vat_id", [Rule::custom(VatIdRule::new(country))]))
    }
}

/// The address's columns from the request: its lines, blank ones dropped, joined by newlines.
fn address_values(form: &AddressRequest) -> Values {
    let lines: Vec<&str> = form
        .address
        .iter()
        .flatten()
        .map(String::as_str)
        .filter(|line| !line.is_empty() && *line != "0")
        .collect();

    fill::fillable(&Value::Object(request_all()), FILLABLE).set("address", lines.join("\n"))
}

/// Whether the request makes the address the default one: `! empty($data['default_address'])`.
fn makes_default() -> bool {
    request_all()
        .get("default_address")
        .is_some_and(|value| !matches!(display(value).as_str(), "" | "0"))
}

/// The customer's default address is one no more.
async fn unset_default(customer_id: Option<u32>) -> laravel::Result<()> {
    db::table("addresses")
        .filter(col("address_type").eq(CustomerAddress::ADDRESS_TYPE))
        .filter(col("customer_id").eq(customer_id))
        .filter(col("default_address").eq(true))
        .update(
            Values::new()
                .set("default_address", false)
                .set("updated_at", laravel::now().timestamp()),
        )
        .await?;

    Ok(())
}

/// A customer's address, found with `CustomerAddress`'s `address_type` scope.
async fn find_or_fail(id: u32) -> laravel::Result<CustomerAddress> {
    match CustomerAddress::query()
        .filter(CustomerAddress::id.eq(id))
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .first()
        .await?
    {
        Some(address) => Ok(address),
        None => Err(laravel::abort(404)),
    }
}

/// `Webkul\Admin\Http\Resources\AddressResource`.
pub fn address_resource(address: &CustomerAddress) -> Value {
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

/// `admin.customers.customers.addresses.index`: the addresses are shown on the customer's page.
pub async fn index(Params(id): Params<u32>) -> laravel::Result<Redirect> {
    Customer::find_or_fail(id).await?;

    Ok(Redirect::to(routes::url(
        "admin.customers.customers.view",
        vec![id.into()],
    )?))
}

/// `admin.customers.customers.addresses.store`.
pub async fn store(Params(id): Params<u32>, request: Request) -> laravel::Result<Json<Value>> {
    Customer::find_or_fail(id).await?;

    let form = request.validate::<AddressRequest>().await?;

    if makes_default() {
        unset_default(Some(id)).await?;
    }

    let address_id = db::table("addresses")
        .insert_get_id(
            address_values(&form)
                .set("address_type", CustomerAddress::ADDRESS_TYPE)
                .set("customer_id", id)
                .set("created_at", laravel::now().timestamp())
                .set("updated_at", laravel::now().timestamp()),
            "id",
        )
        .await?;

    let address = find_or_fail(u32::try_from(address_id).unwrap_or_default()).await?;

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.view.address.create-success", &[]),
        "data": address_resource(&address),
    })))
}

/// `admin.customers.customers.addresses.update`: the address stays its customer's.
pub async fn update(Params(id): Params<u32>, request: Request) -> laravel::Result<Json<Value>> {
    let customer_id = find_or_fail(id).await?.customer_id;

    let form = request.validate::<AddressRequest>().await?;

    if makes_default() {
        unset_default(customer_id).await?;
    }

    db::table("addresses")
        .filter(col("id").eq(id))
        .update(address_values(&form).set("updated_at", laravel::now().timestamp()))
        .await?;

    let address = find_or_fail(id).await?;

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.view.address.update-success", &[]),
        "data": address_resource(&address),
    })))
}

/// `admin.customers.customers.addresses.set_default`: `id` is the customer's, and
/// `set_as_default` names their address that becomes the default.
pub async fn make_default(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    unset_default(Some(id)).await?;

    let address_id = request_all()
        .get("set_as_default")
        .and_then(fill::integer)
        .and_then(|address_id| u32::try_from(address_id).ok());

    let address = match address_id {
        Some(address_id) => {
            CustomerAddress::query()
                .filter(CustomerAddress::id.eq(address_id))
                .filter(CustomerAddress::customer_id.eq(id))
                .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
                .first()
                .await?
        }
        None => None,
    };

    let Some(address) = address else {
        return Err(laravel::abort(404));
    };

    db::table("addresses")
        .filter(col("id").eq(address.id))
        .update(
            Values::new()
                .set("default_address", true)
                .set("updated_at", laravel::now().timestamp()),
        )
        .await?;

    let address = find_or_fail(address.id).await?;

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.view.address.set-default-success", &[]),
        "data": address,
    })))
}

/// `admin.customers.customers.addresses.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    find_or_fail(id).await?;

    db::table("addresses").filter(col("id").eq(id)).delete().await?;

    Ok(Json(json!({
        "message": trans("admin::app.customers.customers.view.address.address-delete-success", &[]),
    })))
}
