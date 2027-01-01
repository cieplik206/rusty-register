//! Port of `Webkul\Sales\Repositories\OrderRepository::create` and `createOrderIfNotThenRetry`:
//! an order placed from the data `OrderResource` made of a cart.

use laravel::db;
use laravel::model::create;
use laravel::numeric::Decimal;
use serde_json::Value;

use super::exceptions::InsufficientInventory;
use super::{downloadable_link_purchased, generators, order_items, reservations};
use crate::cart_rule::CouponUsageLimitExceeded;
use crate::checkout::decimal;
use crate::events::{OrderItemSaved, OrderItemSaving, OrderSaved, OrderSaving};
use crate::models::checkout::{Cart, CartAddress};
use crate::models::sales::{Order, OrderAddress, OrderItem, OrderPayment};
use crate::product::data::to_number;
use crate::support::core::{self, config::display};

/// `OrderRepository::create($data)`: retried up to the configured attempts, except when a coupon
/// is used up, the stock cannot cover an item or the purchase is not reserved.
pub async fn create(data: &Value) -> laravel::Result<Order> {
    let core = core::load().await?;
    let max_attempts = to_number(&core.config_data("sales.order_settings.order_creation.max_retry_attempts"))
        .map_or(3, |attempts| attempts.trunc() as u32);

    let mut attempt = 1;
    loop {
        match db::transaction(async |_| create_order(data).await).await {
            Ok(order) => return Ok(order),
            Err(error)
                if error.downcast_ref::<CouponUsageLimitExceeded>().is_some()
                    || error.downcast_ref::<InsufficientInventory>().is_some()
                    || reservations::is_verdict(&error) =>
            {
                return Err(error);
            }
            Err(error) => {
                tracing::error!(
                    attempt,
                    max_attempts,
                    "OrderRepository:createOrderIfNotThenRetry: {error}"
                );

                if attempt >= max_attempts {
                    return Err(error);
                }

                attempt += 1;
            }
        }
    }
}

/// The `try` of `createOrderIfNotThenRetry`: the order, its payment, addresses and items, their
/// stock, uploaded files and downloadable links (`checkout.order.save.after`).
async fn create_order(data: &Value) -> laravel::Result<Order> {
    if let Some(cart_id) = id(&data["cart_id"])
        && Cart::query()
            .filter(Cart::id.eq(cart_id))
            .lock_for_update()
            .first()
            .await?
            .is_some()
        && let Some(order) = Order::query().filter(Order::cart_id.eq(cart_id as i32)).first().await?
    {
        let payment = order.payment().first().await?;
        if payment.as_ref().map(|p| p.method.as_str()) != data["payment"]["method"].as_str() {
            return Err(laravel::abort_with(
                409,
                "This cart already has an order with another payment method.",
            ));
        }
        return Ok(order);
    }
    let reservation = reservations::claim(data).await?;
    let data = reservation.as_ref().map_or(data, |claim| &claim.data);
    OrderSaving { data: data.clone() }.dispatch().await?;

    let increment_id = generators::order_sequencer().await?;

    let order = create!(Order {
        increment_id: increment_id,
        status: Some(Order::STATUS_PENDING.to_owned()),
        channel_name: string(&data["channel_name"]),
        is_guest: data["is_guest"]
            .as_bool()
            .or_else(|| data["is_guest"].as_i64().map(|flag| flag != 0)),
        customer_email: string(&data["customer_email"]),
        customer_first_name: string(&data["customer_first_name"]),
        customer_last_name: string(&data["customer_last_name"]),
        shipping_method: string(&data["shipping_method"]),
        shipping_title: string(&data["shipping_title"]),
        shipping_description: string(&data["shipping_description"]),
        coupon_code: string(&data["coupon_code"]),
        total_item_count: data["total_item_count"].as_i64().map(|count| count as i32),
        total_qty_ordered: data["total_qty_ordered"].as_i64().map(|qty| qty as i32),
        base_currency_code: string(&data["base_currency_code"]),
        channel_currency_code: string(&data["channel_currency_code"]),
        order_currency_code: string(&data["order_currency_code"]),
        grand_total: amount(&data["grand_total"]),
        base_grand_total: amount(&data["base_grand_total"]),
        sub_total: amount(&data["sub_total"]),
        base_sub_total: amount(&data["base_sub_total"]),
        discount_amount: amount(&data["discount_amount"]),
        base_discount_amount: amount(&data["base_discount_amount"]),
        tax_amount: amount(&data["tax_amount"]),
        base_tax_amount: amount(&data["base_tax_amount"]),
        shipping_amount: amount(&data["shipping_amount"]),
        base_shipping_amount: amount(&data["base_shipping_amount"]),
        shipping_discount_amount: amount(&data["shipping_discount_amount"]),
        base_shipping_discount_amount: amount(&data["base_shipping_discount_amount"]),
        shipping_tax_amount: amount(&data["shipping_tax_amount"]).unwrap_or_default(),
        base_shipping_tax_amount: amount(&data["base_shipping_tax_amount"]).unwrap_or_default(),
        sub_total_incl_tax: amount(&data["sub_total_incl_tax"]).unwrap_or_default(),
        base_sub_total_incl_tax: amount(&data["base_sub_total_incl_tax"]).unwrap_or_default(),
        shipping_amount_incl_tax: amount(&data["shipping_amount_incl_tax"]).unwrap_or_default(),
        base_shipping_amount_incl_tax: amount(&data["base_shipping_amount_incl_tax"]).unwrap_or_default(),
        customer_id: id(&data["customer_id"]),
        customer_type: string(&data["customer_type"]),
        channel_id: id(&data["channel_id"]),
        channel_type: string(&data["channel_type"]),
        cart_id: data["cart_id"].as_i64().map(|id| id as i32),
        applied_cart_rule_ids: string(&data["applied_cart_rule_ids"]),
    })
    .await?;

    let origin = match data["origin"].as_str() {
        Some("storefront") => "storefront",
        Some("admin") => "admin",
        _ => "integration",
    };
    let locale = data["order_locale"].as_str();
    let fee = amount(&data["payment_fee"]).unwrap_or_default();
    let base_fee = amount(&data["base_payment_fee"]).unwrap_or_default();
    let oid = order.id;
    db::query!(
        "UPDATE orders SET origin={origin},order_locale={locale},payment_fee={fee},base_payment_fee={base_fee}
                WHERE id={oid} AND origin<>'historical'"
    )
    .statement()
    .await?;

    if let Some(channel_id) = order.channel_id {
        crate::cms::documents::record(
            order.id,
            order.cart_id,
            channel_id,
            data["document_locale"].as_str().unwrap_or_default(),
            &data["accepted_document_versions"],
        )
        .await?;
    }

    let payment = &data["payment"];
    create!(OrderPayment {
        order_id: Some(order.id),
        method: string(&payment["method"]).unwrap_or_default(),
        method_title: string(&payment["method_title"]),
        additional: Some(payment["additional"].clone()).filter(|additional| !additional.is_null()),
    })
    .await?;

    if data.get("shipping_address").is_some_and(|address| !address.is_null()) {
        create_address(&data["shipping_address"], &order).await?;
    }

    create_address(&data["billing_address"], &order).await?;

    let items = data["items"].as_array().into_iter().flatten();
    let products = items
        .clone()
        .flat_map(|item| std::iter::once(item).chain(item["children"].as_array().into_iter().flatten()))
        .filter_map(|item| id(&item["product_id"]))
        .collect();
    super::lock_stock(products).await?;
    let mut created = Vec::new();

    for item in items {
        OrderItemSaving { data: item.clone() }.dispatch().await?;

        let order_item = create_order_item(item, order.id, None).await?;
        created.push(order_item.id);

        for child in item["children"].as_array().into_iter().flatten() {
            create_order_item(child, order.id, Some(order_item.id)).await?;
        }

        order_items::reserve(&order_item).await?;

        order_items::manage_customizable_options(&order_item).await?;

        downloadable_link_purchased::save_links(&order_item).await?;

        OrderItemSaved { order_item }.dispatch().await?;
    }

    if let Some(reservation) = &reservation {
        reservation.fulfil(order.id, &created).await?;
    }

    OrderSaved { order: order.clone() }.dispatch().await?;

    Ok(order)
}

/// `$order->addresses()->create($address)`: a cart address type becomes the order's
/// (`OrderAddress::creating`).
async fn create_address(address: &Value, order: &Order) -> laravel::Result<OrderAddress> {
    let address_type = match address["address_type"].as_str() {
        Some(CartAddress::ADDRESS_TYPE_SHIPPING) => OrderAddress::ADDRESS_TYPE_SHIPPING.to_owned(),
        Some(CartAddress::ADDRESS_TYPE_BILLING) | None => OrderAddress::ADDRESS_TYPE_BILLING.to_owned(),
        Some(other) => other.to_owned(),
    };

    create!(OrderAddress {
        address_type: address_type,
        order_id: Some(order.id),
        first_name: string(&address["first_name"]).unwrap_or_default(),
        last_name: string(&address["last_name"]).unwrap_or_default(),
        gender: string(&address["gender"]),
        company_name: string(&address["company_name"]),
        address: string(&address["address"]).unwrap_or_default(),
        city: string(&address["city"]).unwrap_or_default(),
        state: string(&address["state"]),
        country: string(&address["country"]),
        postcode: string(&address["postcode"]),
        email: string(&address["email"]),
        phone: string(&address["phone"]),
        vat_id: string(&address["vat_id"]),
        additional: address.get("additional").filter(|v| v.is_object()).cloned(),
    })
    .await
}

/// The size and colour the product had when it was sold: the catalog may rename them later.
async fn traits(product_id: u32, locale: Option<&str>) -> laravel::Result<Option<Value>> {
    Ok(db::query!(
        "SELECT jsonb_object_agg(code,label) FROM (
            SELECT a.code,string_agg(coalesce(nullif(t.label,''),o.admin_name),', ' ORDER BY o.sort_order,o.id) AS label
            FROM product_attribute_values v JOIN attributes a ON a.id=v.attribute_id AND a.code IN ('size','color')
            JOIN attribute_options o ON o.attribute_id=a.id
                AND o.id::text=ANY(string_to_array(coalesce(v.text_value,v.integer_value::text),','))
            LEFT JOIN attribute_option_translations t ON t.attribute_option_id=o.id AND t.locale={locale}
            WHERE v.product_id={product_id} GROUP BY a.code) named WHERE label<>''"
    )
    .scalar::<Option<Value>>()
    .await?
    .flatten())
}

/// `$this->orderItemRepository->create(array_merge($item, ['order_id' => .., 'parent_id' => ..]))`.
async fn create_order_item(item: &Value, order_id: u32, parent_id: Option<u32>) -> laravel::Result<OrderItem> {
    let mut additional = item["additional"].clone();
    if let Some(pid) = id(&item["product_id"]) {
        let ean = db::query!(
            "SELECT v.text_value FROM product_attribute_values v JOIN attributes a ON a.id=v.attribute_id
         WHERE v.product_id={pid} AND a.code='ean' AND v.text_value<>'' ORDER BY v.id LIMIT 1"
        )
        .scalar::<String>()
        .await?;
        if let Some(ean) = ean {
            if !additional.is_object() {
                additional = serde_json::json!({});
            }
            additional["ean"] = Value::String(ean);
        }
        if let Some(traits) = traits(pid, additional["locale"].as_str()).await? {
            if !additional.is_object() {
                additional = serde_json::json!({});
            }
            additional["traits"] = traits;
        }
    }
    create!(OrderItem {
        order_id: Some(order_id),
        parent_id: parent_id,
        product_id: id(&item["product_id"]),
        product_type: string(&item["product_type"]),
        sku: string(&item["sku"]),
        r#type: string(&item["type"]),
        name: string(&item["name"]),
        weight: amount(&item["weight"]),
        total_weight: amount(&item["total_weight"]),
        qty_ordered: item["qty_ordered"].as_i64().map(|qty| qty as i32),
        price: amount(&item["price"]).unwrap_or_default(),
        price_incl_tax: amount(&item["price_incl_tax"]).unwrap_or_default(),
        base_price: amount(&item["base_price"]).unwrap_or_default(),
        base_price_incl_tax: amount(&item["base_price_incl_tax"]).unwrap_or_default(),
        total: amount(&item["total"]).unwrap_or_default(),
        total_incl_tax: amount(&item["total_incl_tax"]).unwrap_or_default(),
        base_total: amount(&item["base_total"]).unwrap_or_default(),
        base_total_incl_tax: amount(&item["base_total_incl_tax"]).unwrap_or_default(),
        tax_percent: amount(&item["tax_percent"]),
        tax_amount: amount(&item["tax_amount"]),
        base_tax_amount: amount(&item["base_tax_amount"]),
        tax_category_id: id(&item["tax_category_id"]),
        discount_percent: amount(&item["discount_percent"]),
        discount_amount: amount(&item["discount_amount"]),
        base_discount_amount: amount(&item["base_discount_amount"]),
        additional: Some(additional).filter(|additional| !additional.is_null()),
        rma_return_period: item["rma_return_period"].as_i64().map(|days| days as i32),
    })
    .await
}

/// A string attribute of the order data, `None` when it is null.
fn string(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        other => Some(display(other)),
    }
}

/// An id attribute of the order data.
fn id(value: &Value) -> Option<u32> {
    to_number(value).map(|id| id as u32)
}

/// A decimal attribute of the order data, as the column stores it.
fn amount(value: &Value) -> Option<Decimal> {
    match value {
        Value::String(text) => text.trim().parse().ok(),
        Value::Number(number) => number.as_f64().map(decimal),
        _ => None,
    }
}
