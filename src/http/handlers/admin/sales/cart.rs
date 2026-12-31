//! Port of `Webkul\Admin\Http\Controllers\Sales\CartController`: the inactive cart an admin
//! builds an order in, and `Webkul\Admin\Http\Resources\CartResource`.

use laravel::db::col;
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use crate::checkout::cart::{Cart, CartSession};
use crate::http::handlers::admin::catalog::products::product_resource;
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::shop::json_resource;
use crate::http::input::Submitted;
use crate::http::validation::IsArray;
use crate::models::cart_rule::{CartRule, CartRuleCoupon};
use crate::models::checkout::{Cart as CartModel, CartAddress, CartItem, CartPayment};
use crate::models::customer::Customer;
use crate::models::product::Product;
use crate::product::types;
use crate::support::core::config::is_truthy;
use crate::support::core::rules::{AddressLines, PhoneNumber, PostCode, StateBelongsToCountry};
use crate::support::php::php_float;
use crate::support::translator::trans;
use crate::support::{core, routes};
use crate::{payment, shipping, tax};

fn to_f64(amount: &Decimal) -> f64 {
    amount.to_string().parse().unwrap_or_default()
}

fn price(amount: Option<&Decimal>) -> String {
    core::current().format_base_price(Some(amount.map(to_f64).unwrap_or_default()))
}

/// `Webkul\Admin\Http\Resources\AddressResource` of a cart address.
fn address_resource(address: Option<&CartAddress>) -> Value {
    let Some(address) = address else {
        return Value::Null;
    };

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

/// `Webkul\Admin\Http\Resources\CartItemResource`.
pub async fn cart_item_resource(item: &CartItem) -> laravel::Result<Value> {
    let product = Product::find(item.product_id).await?;

    let options = item
        .additional
        .as_ref()
        .and_then(|additional| additional.get("attributes"))
        .map(|attributes| match attributes {
            Value::Object(attributes) => attributes.values().cloned().collect(),
            Value::Array(attributes) => attributes.clone(),
            _ => Vec::new(),
        })
        .unwrap_or_default();

    Ok(json!({
        "id": item.id,
        "cart_id": item.cart_id,
        "product_id": item.product_id,
        "sku": item.sku,
        "quantity": item.quantity,
        "can_change_qty": product.as_ref().is_some_and(|product| types::show_quantity_box(&product.r#type)),
        "type": item.r#type,
        "name": item.name,
        "price": item.base_price,
        "formatted_price": price(Some(&item.base_price)),
        "price_incl_tax": item.base_price_incl_tax,
        "formatted_price_incl_tax": price(Some(&item.base_price_incl_tax)),
        "total": item.base_total,
        "formatted_total": price(Some(&item.base_total)),
        "total_incl_tax": item.base_total_incl_tax,
        "formatted_total_incl_tax": price(Some(&item.base_total_incl_tax)),
        "options": options,
        "additional": item.additional.clone().filter(Value::is_object).unwrap_or_else(|| json!({})),
        "product": match &product {
            Some(product) => product_resource(product).await?,
            None => Value::Null,
        },
    }))
}

/// The cart's address of the type.
async fn cart_address(cart_id: u32, address_type: &str) -> laravel::Result<Option<CartAddress>> {
    CartAddress::query()
        .filter(CartAddress::cart_id.eq(cart_id))
        .filter(CartAddress::address_type.eq(address_type))
        .first()
        .await
}

/// `Webkul\Admin\Http\Resources\CartResource`.
pub async fn cart_resource(cart: &CartModel) -> laravel::Result<Value> {
    let core = core::current();

    let items = CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .filter(CartItem::parent_id.is_null())
        .get()
        .await?;

    let selected_shipping_rate = cart.selected_shipping_rate().await?;

    let taxes: Map<String, Value> = tax::get_tax_rates_with_amount(
        &json!({
            "items": serde_json::to_value(&items)?,
            "selected_shipping_rate": serde_json::to_value(&selected_shipping_rate)?,
        }),
        true,
    )
    .await?
    .into_iter()
    .map(|(rate, amount)| (rate, json!(core.format_base_price(Some(amount)))))
    .collect();

    let mut item_resources = Vec::with_capacity(items.len());
    for item in &items {
        item_resources.push(cart_item_resource(item).await?);
    }

    let payment = CartPayment::query()
        .filter(CartPayment::cart_id.eq(cart.id))
        .first()
        .await?;
    let payment_method = payment.as_ref().map(|payment| payment.method.clone());

    Ok(json!({
        "id": cart.id,
        "is_guest": cart.is_guest,
        "customer_id": cart.customer_id,
        "items_count": cart.items_count,
        "items_qty": cart.items_qty.as_ref().map(|qty| php_float(to_f64(qty))),
        "sub_total": cart.base_sub_total,
        "formatted_sub_total": price(cart.base_sub_total.as_ref()),
        "sub_total_incl_tax": cart.base_sub_total_incl_tax,
        "formatted_sub_total_incl_tax": price(Some(&cart.base_sub_total_incl_tax)),
        "shipping_method": cart.shipping_method,
        "shipping_amount": cart.base_shipping_amount,
        "formatted_shipping_amount": price(Some(&cart.base_shipping_amount)),
        "shipping_amount_incl_tax": cart.base_shipping_amount_incl_tax,
        "formatted_shipping_amount_incl_tax": price(Some(&cart.base_shipping_amount_incl_tax)),
        "tax_total": cart.base_tax_total,
        "formatted_tax_total": price(cart.base_tax_total.as_ref()),
        "applied_taxes": if taxes.is_empty() { json!([]) } else { Value::Object(taxes) },
        "coupon_code": cart.coupon_code,
        "discount_amount": cart.base_discount_amount,
        "formatted_discount_amount": price(cart.base_discount_amount.as_ref()),
        "grand_total": cart.base_grand_total,
        "formatted_grand_total": price(cart.base_grand_total.as_ref()),
        "items": item_resources,
        "billing_address": address_resource(cart_address(cart.id, CartAddress::ADDRESS_TYPE_BILLING).await?.as_ref()),
        "shipping_address": address_resource(cart_address(cart.id, CartAddress::ADDRESS_TYPE_SHIPPING).await?.as_ref()),
        "have_stockable_items": cart.have_stockable_items().await?,
        "payment_method": payment_method,
        "payment_method_title": payment.as_ref().map_or(Value::Null, |payment| {
            json!(crate::payment::display_title(&core, &payment.method, payment.method_title.as_deref()))
        }),
    }))
}

/// The `Cart` facade holding the cart.
async fn holding(cart: CartModel) -> laravel::Result<Cart> {
    let cart_facade = Cart::new(CartSession::default(), None);
    cart_facade.set_cart(cart).await?;

    Ok(cart_facade)
}

/// The resource of the cart the facade holds.
async fn held_resource(cart_facade: &Cart) -> laravel::Result<Value> {
    match cart_facade.get_cart().await? {
        Some(cart) => cart_resource(&cart).await,
        None => Ok(Value::Null),
    }
}

/// `admin.sales.cart.index`.
pub async fn index(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;

    let mut response = json!({ "data": cart_resource(&cart).await? });

    if let Some(info) = session.get::<Value>("info") {
        response["message"] = info;
    }

    Ok(json_resource(response))
}

/// `admin.sales.cart.store`: an inactive cart for the customer, on their channel.
pub async fn store() -> laravel::Result<Response> {
    let customer_id = request_all()
        .get("customer_id")
        .and_then(crate::support::core::repositories::fill::integer)
        .and_then(|id| u32::try_from(id).ok())
        .unwrap_or_default();
    let customer = Customer::find_or_fail(customer_id).await?;

    let channel_id = customer
        .channel_id
        .or_else(|| core::current().default_channel().map(|channel| channel.id));

    let result = Cart::new(CartSession::default(), Some(customer))
        .create_inactive_cart(channel_id)
        .await;

    Ok(json_resource(match result {
        Ok(cart) => json!({
            "data": cart_resource(&cart).await?,
            "redirect_url": routes::url("admin.sales.orders.create", vec![cart.id.into()])?,
        }),
        Err(error) => json!({ "message": error.to_string() }),
    }))
}

/// `(int)`-castable input: what `integer` passes.
struct Integer;

impl ValidationRule for Integer {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let valid = match field.value.map(Submitted::of) {
            None | Some(Submitted::Null) => true,
            Some(Submitted::Number(number)) => number.as_i64().is_some() || number.as_u64().is_some(),
            Some(Submitted::String(text)) => text.trim().parse::<i64>().is_ok(),
            Some(Submitted::Bool(_)) => false,
            Some(_) => false,
        };

        if valid {
            return Ok(());
        }

        Err(field.reject(laravel::validation::Message::new(trans("validation.integer", &[]))))
    }
}

/// `storeItem`'s rules.
#[laravel::input]
pub struct StoreItem {
    #[validate(required, exists(Product::id))]
    product_id: u32,
    #[validate(min_value(1))]
    quantity: Option<u32>,
}

impl ValidatesRequest for StoreItem {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .field("qty", [Rule::custom(IsArray)])
            .keyed("qty")
            .each_value("qty", (Rule::custom(Integer), Rule::min_value(0)))
            .field("bundle_option_qty", [Rule::custom(IsArray)])
            .keyed("bundle_option_qty")
            .each_value("bundle_option_qty", (Rule::custom(Integer), Rule::min_value(1))))
    }
}

/// `admin.sales.cart.items.store`: the product, with the options posted, goes in the cart.
pub async fn store_item(Params(cart_id): Params<u32>, request: Request) -> laravel::Result<Response> {
    let form = request.validate::<StoreItem>().await?;

    let cart = CartModel::find_or_fail(cart_id).await?;
    let cart_facade = holding(cart).await?;

    let product = Product::find_or_fail(form.product_id).await?;

    match cart_facade.add_product(&product, Value::Object(request_all())).await {
        Ok(_) => Ok(json_resource(json!({
            "data": held_resource(&cart_facade).await?,
            "message": trans("admin::app.sales.orders.create.cart.success-add-to-cart", &[]),
        }))),
        Err(error) => Ok(json_resource(json!({ "message": error.to_string() }))),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct DestroyItem {
    #[validate(required, exists(CartItem::id))]
    cart_item_id: u32,
}

/// `admin.sales.cart.items.destroy`.
pub async fn destroy_item(Params(cart_id): Params<u32>, Valid(form): Valid<DestroyItem>) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(cart_id).await?;
    let cart_facade = holding(cart).await?;

    cart_facade.remove_item(form.cart_item_id).await?;
    cart_facade.collect_totals().await?;

    Ok(json_resource(json!({
        "data": held_resource(&cart_facade).await?,
        "message": trans("admin::app.sales.orders.create.cart.success-remove", &[]),
    })))
}

/// `admin.sales.cart.items.update`: the quantities posted.
pub async fn update_item(Params(cart_id): Params<u32>) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(cart_id).await?;
    let cart_facade = holding(cart).await?;

    match cart_facade.update_items(Value::Object(request_all())).await {
        Ok(_) => Ok(json_resource(json!({
            "data": held_resource(&cart_facade).await?,
            "message": trans("admin::app.sales.orders.create.cart.success-update", &[]),
        }))),
        Err(error) => Ok(json_resource(json!({ "message": error.to_string() }))),
    }
}

/// `Webkul\Admin\Http\Requests\CartAddressRequest`: the billing address when posted, and the
/// shipping address when the billing one isn't used for shipping on a cart that ships.
#[laravel::input]
pub struct CartAddressRequest {}

impl CartAddressRequest {
    fn address_rules(rules: Rules, address_type: &str, input: &Map<String, Value>) -> Rules {
        let country = input
            .get(address_type)
            .and_then(|address| address.get("country"))
            .cloned()
            .unwrap_or(Value::Null);

        rules
            .nullable(format!("{address_type}.company_name"))
            .field(format!("{address_type}.company_name"), [Rule::max_length(255)])
            .field(
                format!("{address_type}.first_name"),
                (Rule::required(), Rule::max_length(255)),
            )
            .field(
                format!("{address_type}.last_name"),
                (Rule::required(), Rule::max_length(255)),
            )
            .field(
                format!("{address_type}.email"),
                (Rule::required(), Rule::max_length(255)),
            )
            .field(
                format!("{address_type}.address"),
                (
                    Rule::required(),
                    Rule::custom(IsArray),
                    Rule::min_items(1),
                    Rule::custom(AddressLines),
                ),
            )
            .field(
                format!("{address_type}.city"),
                (Rule::required(), Rule::max_length(255)),
            )
            .field(format!("{address_type}.country"), [Rule::required()])
            .field(
                format!("{address_type}.state"),
                (
                    Rule::required(),
                    Rule::max_length(255),
                    Rule::custom(StateBelongsToCountry::new(country)),
                ),
            )
            .field(
                format!("{address_type}.postcode"),
                (Rule::required(), Rule::max_length(255), Rule::custom(PostCode)),
            )
            .field(
                format!("{address_type}.phone"),
                (Rule::required(), Rule::max_length(255), Rule::custom(PhoneNumber)),
            )
    }
}

impl ValidatesRequest for CartAddressRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, mut rules: Rules) -> laravel::Result<Rules> {
        let input = request_all();

        if input.contains_key("billing") {
            rules = Self::address_rules(rules, "billing", &input);
        }

        let uses_billing_for_shipping = input
            .get("billing")
            .and_then(|billing| billing.get("use_for_shipping"))
            .is_some_and(is_truthy);

        if !uses_billing_for_shipping {
            let cart_id: u32 = request
                .current_route()
                .and_then(|route| route.param("id"))
                .and_then(|id| id.parse().ok())
                .unwrap_or_default();

            let ships = match CartModel::find(cart_id).await? {
                Some(cart) => cart.have_stockable_items().await?,
                None => false,
            };

            if ships {
                rules = Self::address_rules(rules, "shipping", &input);
            }
        }

        Ok(rules)
    }
}

/// `Shipping::collectRates()`: the rates grouped by carrier, each with its
/// `base_formatted_price`.
fn rates_json(rates: &shipping::CollectedRates) -> laravel::Result<Value> {
    let core = core::current();
    let mut grouped = Map::new();

    for (carrier, carrier_rates) in &rates.shipping_methods {
        let mut list = Vec::with_capacity(carrier_rates.rates.len());

        for rate in &carrier_rates.rates {
            let mut rate_data = serde_json::to_value(rate)?;
            rate_data["base_formatted_price"] = json!(core.currency_now(rate.base_price.unwrap_or_default()));
            list.push(rate_data);
        }

        grouped.insert(
            carrier.clone(),
            json!({ "carrier_title": carrier_rates.carrier_title, "rates": list }),
        );
    }

    Ok(json!({
        "shippingMethods": if grouped.is_empty() { json!([]) } else { Value::Object(grouped) },
    }))
}

/// `Payment::getSupportedPaymentMethods()` of an order the admin places by hand: the methods
/// packages register as paid offline that are available for the cart. An online method is
/// never offered here.
async fn payment_methods(cart_facade: &Cart) -> laravel::Result<Value> {
    Ok(json!({ "payment_methods": payment::available_offline_methods(cart_facade).await? }))
}

/// `admin.sales.cart.addresses.store`: the addresses are saved, then the shipping rates or, for a
/// cart that doesn't ship, the payment methods are offered.
pub async fn store_address(Params(id): Params<u32>, request: Request) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;

    request.validate::<CartAddressRequest>().await?;

    let cart_facade = holding(cart.clone()).await?;

    if cart_facade.has_error().await? {
        let errors = cart_facade.get_errors().await?;

        return Ok((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "message": errors
                    .get("message")
                    .cloned()
                    .unwrap_or_else(|| json!(trans("admin::app.sales.orders.create.error", &[]))),
            })),
        )
            .into_response());
    }

    cart_facade.save_addresses(Value::Object(request_all())).await?;
    cart_facade.collect_totals().await?;

    if cart.have_stockable_items().await? {
        return Ok(json_resource(match shipping::collect_rates(&cart_facade).await? {
            Some(rates) => json!({ "redirect": false, "data": rates_json(&rates)? }),
            None => json!({
                "redirect": true,
                "redirect_url": routes::url("shop.checkout.cart.index", vec![])?,
            }),
        }));
    }

    Ok(json_resource(json!({
        "redirect": false,
        "data": payment_methods(&cart_facade).await?,
    })))
}

/// The `403` the shipping and payment steps answer when the cart can't take them.
fn back_to_cart() -> laravel::Result<Response> {
    Ok((
        StatusCode::FORBIDDEN,
        Json(json!({ "redirect_url": routes::url("shop.checkout.cart.index", vec![])? })),
    )
        .into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreShippingMethod {
    #[validate(required)]
    shipping_method: String,
}

/// `admin.sales.cart.shipping_methods.store`.
pub async fn store_shipping_method(
    Params(id): Params<u32>,
    Valid(form): Valid<StoreShippingMethod>,
) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;
    let cart_facade = holding(cart).await?;

    if cart_facade.has_error().await?
        || form.shipping_method.is_empty()
        || !cart_facade.save_shipping_method(&form.shipping_method).await?
    {
        return back_to_cart();
    }

    cart_facade.collect_totals().await?;

    Ok(Json(payment_methods(&cart_facade).await?).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct StorePaymentMethod {
    #[validate(required)]
    payment: Value,
}

/// `admin.sales.cart.payment_methods.store`.
pub async fn store_payment_method(
    Params(id): Params<u32>,
    Valid(form): Valid<StorePaymentMethod>,
) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;
    let cart_facade = holding(cart).await?;

    let method = form.payment.get("method").and_then(Value::as_str).unwrap_or_default();

    if cart_facade.has_error().await?
        || !is_truthy(&form.payment)
        || !payment::is_offline_available(&cart_facade, method).await?
        || cart_facade.save_payment_method(&form.payment).await?.is_none()
    {
        return back_to_cart();
    }

    cart_facade.collect_totals().await?;

    Ok(Json(json!({ "cart": held_resource(&cart_facade).await? })).into_response())
}

#[laravel::input]
#[validate(anyone)]
pub struct StoreCoupon {
    #[validate(required)]
    code: String,
}

/// `admin.sales.cart.store_coupon`.
pub async fn store_coupon(Params(id): Params<u32>, Valid(form): Valid<StoreCoupon>) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;
    let cart_facade = holding(cart).await?;

    let answer = |status: StatusCode, key: &str, data: Value| {
        (status, Json(json!({ "data": data, "message": trans(key, &[]) }))).into_response()
    };

    let result: laravel::Result<Response> = async {
        let coupon = CartRuleCoupon::query()
            .filter(col("code").eq(form.code.as_str()))
            .first()
            .await?;

        let Some(coupon) = coupon else {
            return Ok(answer(
                StatusCode::NOT_FOUND,
                "admin::app.sales.orders.create.coupon-not-found",
                held_resource(&cart_facade).await?,
            ));
        };

        let rule_active = CartRule::find(coupon.cart_rule_id)
            .await?
            .is_some_and(|rule| rule.status);

        if rule_active {
            let current_code = cart_facade.get_cart().await?.and_then(|cart| cart.coupon_code);

            if current_code.is_some() && current_code == coupon.code {
                return Ok(answer(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "admin::app.sales.orders.create.coupon-already-applied",
                    held_resource(&cart_facade).await?,
                ));
            }

            cart_facade
                .set_coupon_code(coupon.code.as_deref())
                .await?
                .collect_totals()
                .await?;

            let applied = cart_facade.get_cart().await?.and_then(|cart| cart.coupon_code);

            if applied.is_some() && applied == coupon.code {
                return Ok(answer(
                    StatusCode::OK,
                    "admin::app.sales.orders.create.coupon-applied",
                    held_resource(&cart_facade).await?,
                ));
            }
        }

        Ok(answer(
            StatusCode::NOT_FOUND,
            "admin::app.sales.orders.create.coupon-not-found",
            held_resource(&cart_facade).await?,
        ))
    }
    .await;

    match result {
        Ok(response) => Ok(response),
        Err(_) => Ok(answer(
            StatusCode::INTERNAL_SERVER_ERROR,
            "admin::app.sales.orders.create.coupon-error",
            held_resource(&cart_facade).await?,
        )),
    }
}

/// `admin.sales.cart.remove_coupon`.
pub async fn destroy_coupon(Params(id): Params<u32>) -> laravel::Result<Response> {
    let cart = CartModel::find_or_fail(id).await?;
    let cart_facade = holding(cart).await?;

    cart_facade.remove_coupon_code().await?.collect_totals().await?;

    Ok(json_resource(json!({
        "data": held_resource(&cart_facade).await?,
        "message": trans("admin::app.sales.orders.create.coupon-remove", &[]),
    })))
}
