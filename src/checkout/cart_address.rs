//! Port of `packages/Webkul/Checkout/src/Helpers/CartAddress.php`: the billing and shipping
//! addresses of a cart.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value};

use super::cart::BillingAddressNotFound;
use crate::models::checkout::{Cart, CartAddress};
use crate::models::customer::CustomerAddress;
use crate::product::data::{sql_value, to_number};
use crate::support::core::config::is_truthy;

/// `CartAddress::BILLING_FIELDS`.
pub const BILLING_FIELDS: [&str; 13] = [
    "use_for_shipping",
    "default_address",
    "company_name",
    "first_name",
    "last_name",
    "vat_id",
    "email",
    "address",
    "country",
    "state",
    "city",
    "postcode",
    "phone",
];

/// `CartAddress::SHIPPING_FIELDS`.
pub const SHIPPING_FIELDS: [&str; 11] = [
    "default_address",
    "company_name",
    "first_name",
    "last_name",
    "email",
    "address",
    "country",
    "state",
    "city",
    "postcode",
    "phone",
];

/// Port of `CartAddress::save`: write the posted billing and shipping addresses.
pub async fn save(cart: &Cart, params: &Value) -> laravel::Result<()> {
    let billing = update_or_create_billing(cart, &params["billing"]).await?;
    let id = billing.id;
    let requested = params["invoice_requested"].as_bool();
    let note = params["buyer_note"].as_str().filter(|v| !v.is_empty());
    if note.is_some_and(|s| s.chars().count() > 1000)
        || (params.get("invoice_requested").is_some() && requested.is_none())
    {
        return Err(laravel::abort(422));
    }
    let facts = serde_json::json!({"invoice_requested":requested,"buyer_note":note});
    db::query!("UPDATE addresses SET additional=coalesce(additional,jsonb_build_object()::jsonb) || {facts}::jsonb WHERE id={id}").statement().await?;

    let shipping = params
        .get("shipping")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));

    update_or_create_shipping(cart, &shipping).await?;

    Ok(())
}

/// Port of `CartAddress::customerAddressId`: the customer's saved address a posted address was
/// taken from, when it is the cart customer's.
pub async fn customer_address_id(cart: &Cart, params: &Value) -> laravel::Result<Option<u32>> {
    let Some(customer_id) = cart.customer_id else {
        return Ok(None);
    };

    if params.get("address_type").and_then(Value::as_str) != Some("customer") {
        return Ok(None);
    }

    let Some(id) = params.get("id").filter(|id| is_truthy(id)).and_then(to_number) else {
        return Ok(None);
    };

    let address = CustomerAddress::query()
        .filter(CustomerAddress::address_type.eq(CustomerAddress::ADDRESS_TYPE))
        .filter(CustomerAddress::id.eq(id as u32))
        .first()
        .await?;

    Ok(address
        .filter(|address| address.customer_id == Some(customer_id))
        .map(|address| address.id))
}

/// Port of `CartAddress::updateOrCreateBilling`.
pub async fn update_or_create_billing(cart: &Cart, params: &Value) -> laravel::Result<CartAddress> {
    let mut values = only(params, &BILLING_FIELDS);

    values.insert("address_type".into(), CartAddress::ADDRESS_TYPE_BILLING.into());
    values.insert(
        "parent_address_id".into(),
        customer_address_id(cart, params).await?.into(),
    );
    values.insert("cart_id".into(), cart.id.into());
    values.insert("customer_id".into(), cart.customer_id.into());
    values.insert("address".into(), implode_lines(&params["address"]).into());
    values.insert(
        "use_for_shipping".into(),
        params.get("use_for_shipping").is_some_and(is_truthy).into(),
    );

    match cart.billing_address().first().await? {
        Some(address) => update(address, &values).await,
        None => create(&values).await,
    }
}

/// Port of `CartAddress::updateOrCreateShipping`: `None` for a cart with nothing to ship, or when
/// no shipping address is posted; fails with [`BillingAddressNotFound`] before the cart has a
/// billing address.
pub async fn update_or_create_shipping(cart: &Cart, params: &Value) -> laravel::Result<Option<CartAddress>> {
    if !cart.have_stockable_items().await? {
        return Ok(None);
    }

    let Some(billing_address) = cart.billing_address().first().await? else {
        return Err(BillingAddressNotFound(String::new()).into());
    };

    let mut values = if billing_address.use_for_shipping {
        shipping_params_from_billing(cart, &billing_address)
    } else {
        match shipping_params_from_request(cart, params).await? {
            Some(values) => values,
            None => return Ok(None),
        }
    };

    let address = match cart.shipping_address().first().await? {
        Some(address) => update(address, &values).await?,
        None => {
            values.insert("default_address".into(), 0.into());

            create(&values).await?
        }
    };

    Ok(Some(address))
}

/// Port of `CartAddress::shippingParamsFromBilling`.
fn shipping_params_from_billing(cart: &Cart, billing_address: &CartAddress) -> Map<String, Value> {
    let billing = serde_json::to_value(billing_address).unwrap_or_default();
    let mut values = only(&billing, &SHIPPING_FIELDS);

    values.insert("address_type".into(), CartAddress::ADDRESS_TYPE_SHIPPING.into());
    values.insert("parent_address_id".into(), billing_address.parent_address_id.into());
    values.insert("cart_id".into(), cart.id.into());
    values.insert("customer_id".into(), cart.customer_id.into());

    values
}

/// Port of `CartAddress::shippingParamsFromRequest`.
async fn shipping_params_from_request(cart: &Cart, params: &Value) -> laravel::Result<Option<Map<String, Value>>> {
    if params.as_object().is_none_or(Map::is_empty) {
        return Ok(None);
    }

    let mut values = only(params, &SHIPPING_FIELDS);

    values.insert("address_type".into(), CartAddress::ADDRESS_TYPE_SHIPPING.into());
    values.insert(
        "parent_address_id".into(),
        customer_address_id(cart, params).await?.into(),
    );
    values.insert("cart_id".into(), cart.id.into());
    values.insert("customer_id".into(), cart.customer_id.into());
    values.insert("address".into(), implode_lines(&params["address"]).into());

    Ok(Some(values))
}

/// `collect($params)->only($fields)`.
fn only(params: &Value, fields: &[&str]) -> Map<String, Value> {
    fields
        .iter()
        .filter_map(|field| params.get(*field).map(|value| ((*field).to_owned(), value.clone())))
        .collect()
}

/// `implode(PHP_EOL, $params['address'])`.
fn implode_lines(lines: &Value) -> String {
    match lines {
        Value::Array(lines) => lines
            .iter()
            .map(crate::support::core::config::display)
            .collect::<Vec<_>>()
            .join("\n"),
        other => crate::support::core::config::display(other),
    }
}

/// The address attributes as columns.
fn columns(values: &Map<String, Value>) -> Values {
    values.iter().fold(Values::new(), |columns, (column, value)| {
        columns.set(column, sql_value(value))
    })
}

/// `$this->cartAddressRepository->create($params)`.
async fn create(values: &Map<String, Value>) -> laravel::Result<CartAddress> {
    let now = laravel::now();
    let id = db::table("addresses")
        .insert_get_id(
            columns(values).set("created_at", now.clone()).set("updated_at", now),
            "id",
        )
        .await?;

    CartAddress::query()
        .find_or_fail(u32::try_from(id).unwrap_or_default())
        .await
}

/// `$this->cartAddressRepository->update($params, $id)`.
async fn update(mut address: CartAddress, values: &Map<String, Value>) -> laravel::Result<CartAddress> {
    db::table("addresses")
        .filter(col("id").eq(address.id))
        .update(columns(values).set("updated_at", laravel::now()))
        .await?;

    address.refresh().await?;

    Ok(address)
}
