//! Port of `packages/Webkul/Sales/src/Transformers`: a cart turned into the data an order is
//! created from (`(new OrderResource($cart))->jsonSerialize()`).
//!
//! The cart's decimal columns are read as PDO hands them to PHP, as strings, so the order keeps
//! the cart's amounts to the digit.

use laravel::db::{self, col};
use laravel::numeric::Decimal;
use serde_json::{Map, Value, json};

use crate::models::checkout::{Cart, CartAddress, CartItem, CartPayment};
use crate::support::core::{self, config::display};

/// A decimal column as PHP reads it.
fn decimal(value: &Decimal) -> Value {
    Value::String(value.to_string())
}

fn optional_decimal(value: Option<&Decimal>) -> Value {
    value.map_or(Value::Null, decimal)
}

/// `new OrderResource($cart)`.
pub async fn order_resource(cart: &Cart) -> laravel::Result<Value> {
    order_resource_with_payment_data(cart, Value::Null).await
}

/// `new OrderResource($cart)` for a request whose `orderData` input the payment keeps as its
/// `additional`.
pub async fn order_resource_with_payment_data(cart: &Cart, order_data: Value) -> laravel::Result<Value> {
    let core = core::load().await?;

    let have_stockable_items = cart.have_stockable_items().await?;
    let selected_shipping_rate = cart.selected_shipping_rate().await?;
    let billing_address = cart.billing_address().first().await?;
    let shipping_address = cart.shipping_address().first().await?;
    let payment = cart.payment().first().await?;

    let channel = core.channel_by_id(cart.channel_id);

    let mut data = Map::new();
    data.insert("origin".into(), json!("storefront"));
    data.insert(
        "order_locale".into(),
        json!(core.current_locale().map(|locale| locale.code.clone())),
    );
    data.insert("cart_id".into(), json!(cart.id));
    data.insert("is_guest".into(), json!(cart.is_guest));
    data.insert("customer_id".into(), json!(cart.customer_id));

    let customer = match cart.customer_id {
        Some(id) => crate::models::customer::Customer::find(id).await?,
        None => None,
    };
    data.insert(
        "customer_type".into(),
        json!(customer.map(|_| "Webkul\\Customer\\Models\\Customer")),
    );
    data.insert("customer_email".into(), json!(cart.customer_email));
    data.insert("customer_first_name".into(), json!(cart.customer_first_name));
    data.insert("customer_last_name".into(), json!(cart.customer_last_name));
    data.insert("channel_id".into(), json!(cart.channel_id));
    data.insert(
        "channel_name".into(),
        json!(channel.map(|channel| core.channel_name(channel))),
    );
    data.insert("channel_type".into(), json!("Webkul\\Core\\Models\\Channel"));
    data.insert("total_item_count".into(), json!(cart.items_count.unwrap_or(0)));
    data.insert(
        "total_qty_ordered".into(),
        json!(
            cart.items_qty
                .as_ref()
                .map_or(0, |qty| crate::checkout::float(qty).trunc() as i64)
        ),
    );
    data.insert("base_currency_code".into(), json!(cart.base_currency_code));
    data.insert("channel_currency_code".into(), json!(cart.channel_currency_code));
    data.insert("order_currency_code".into(), json!(cart.cart_currency_code));
    data.insert("grand_total".into(), optional_decimal(cart.grand_total.as_ref()));
    data.insert(
        "base_grand_total".into(),
        optional_decimal(cart.base_grand_total.as_ref()),
    );
    data.insert("sub_total".into(), optional_decimal(cart.sub_total.as_ref()));
    data.insert("sub_total_incl_tax".into(), decimal(&cart.sub_total_incl_tax));
    data.insert("base_sub_total".into(), optional_decimal(cart.base_sub_total.as_ref()));
    data.insert("base_sub_total_incl_tax".into(), decimal(&cart.base_sub_total_incl_tax));
    data.insert("tax_amount".into(), optional_decimal(cart.tax_total.as_ref()));
    data.insert("base_tax_amount".into(), optional_decimal(cart.base_tax_total.as_ref()));
    data.insert(
        "shipping_tax_amount".into(),
        selected_shipping_rate
            .as_ref()
            .map_or(json!(0), |rate| decimal(&rate.tax_amount)),
    );
    data.insert(
        "base_shipping_tax_amount".into(),
        selected_shipping_rate
            .as_ref()
            .map_or(json!(0), |rate| decimal(&rate.base_tax_amount)),
    );
    data.insert("coupon_code".into(), json!(cart.coupon_code));
    data.insert("applied_cart_rule_ids".into(), json!(cart.applied_cart_rule_ids));
    data.insert(
        "discount_amount".into(),
        optional_decimal(cart.discount_amount.as_ref()),
    );
    data.insert(
        "base_discount_amount".into(),
        optional_decimal(cart.base_discount_amount.as_ref()),
    );
    data.insert(
        "billing_address".into(),
        order_address_resource(billing_address.as_ref()),
    );

    if have_stockable_items {
        // `$this->selected_shipping_rate->method` on a cart without a rate is `null`.
        let rate = selected_shipping_rate.as_ref();
        data.insert("shipping_method".into(), json!(rate.map(|rate| &rate.method)));
        data.insert(
            "shipping_title".into(),
            json!(match rate {
                Some(rate) if rate.carrier_title == rate.method_title => rate.method_title.clone(),
                _ => format!(
                    "{} - {}",
                    rate.map_or("", |rate| rate.carrier_title.as_str()),
                    rate.map_or("", |rate| rate.method_title.as_str())
                ),
            }),
        );
        data.insert(
            "shipping_description".into(),
            json!(rate.and_then(|rate| rate.method_description.clone())),
        );
        data.insert("shipping_amount".into(), json!(rate.and_then(|rate| rate.price)));
        data.insert(
            "base_shipping_amount".into(),
            json!(rate.and_then(|rate| rate.base_price)),
        );
        data.insert(
            "shipping_amount_incl_tax".into(),
            rate.map_or(Value::Null, |rate| decimal(&rate.price_incl_tax)),
        );
        data.insert(
            "base_shipping_amount_incl_tax".into(),
            rate.map_or(Value::Null, |rate| decimal(&rate.base_price_incl_tax)),
        );
        data.insert(
            "shipping_discount_amount".into(),
            rate.map_or(Value::Null, |rate| decimal(&rate.discount_amount)),
        );
        data.insert(
            "base_shipping_discount_amount".into(),
            rate.map_or(Value::Null, |rate| decimal(&rate.base_discount_amount)),
        );
        data.insert(
            "shipping_address".into(),
            order_address_resource(shipping_address.as_ref()),
        );
    }

    data.insert("document_locale".into(), json!(core.requested_locale_code()));
    let mut payment_data = order_data;
    if let Some(payment) = payment_data.as_object_mut() {
        if let Some(versions) = payment.remove("accepted_document_versions") {
            data.insert("accepted_document_versions".into(), versions);
        }
        if let Some(locale) = payment.remove("document_locale") {
            data.insert("document_locale".into(), locale);
        }
    }
    if let Some(accepted) = crate::cms::documents::for_cart(cart.id).await? {
        data.insert("document_locale".into(), json!(accepted.locale));
        data.insert("accepted_document_versions".into(), accepted.version_ids);
    }
    data.insert("payment".into(), order_payment_resource(payment.as_ref(), payment_data));

    let mut items = Vec::new();
    for item in cart.items().get().await? {
        items.push(order_item_resource(&item, None).await?);
    }
    data.insert("items".into(), Value::Array(items));

    Ok(Value::Object(data))
}

/// `(new OrderAddressResource($address))->jsonSerialize()`: an empty array for no address.
pub fn order_address_resource(address: Option<&CartAddress>) -> Value {
    let Some(address) = address else {
        return json!([]);
    };

    json!({
        "address_type": address.address_type,
        "first_name": address.first_name,
        "last_name": address.last_name,
        "gender": address.gender,
        "company_name": address.company_name,
        "address": address.address,
        "city": address.city,
        "state": address.state,
        "country": address.country,
        "postcode": address.postcode,
        "email": address.email,
        "phone": address.phone,
        "vat_id": address.vat_id,
        "additional":address.additional,
    })
}

/// `(new OrderPaymentResource($payment))->jsonSerialize()`.
pub fn order_payment_resource(payment: Option<&CartPayment>, order_data: Value) -> Value {
    let Some(payment) = payment else {
        return json!([]);
    };

    json!({
        "method": payment.method,
        "method_title": payment.method_title,
        "additional": order_data,
    })
}

/// `(new OrderItemResource($item))->jsonSerialize()`, with its children.
pub async fn order_item_resource(item: &CartItem, parent: Option<&CartItem>) -> laravel::Result<Value> {
    let core = core::load().await?;

    let quantity = i64::from(item.quantity);
    // A configurable child denotes the selected SKU. Only bundle parts have a multiplier.
    let child_quantity = |parent: &CartItem| {
        let units = if parent.r#type.as_deref() == Some("configurable") {
            1
        } else {
            quantity
        };
        units * i64::from(parent.quantity)
    };
    let qty_ordered = match (item.parent_id, parent) {
        (Some(_), Some(parent)) => child_quantity(parent),
        (Some(parent_id), None) => match CartItem::find(parent_id).await? {
            Some(parent) => child_quantity(&parent),
            None => 0,
        },
        _ => quantity,
    };

    let mut additional = match item.additional.clone() {
        Some(Value::Object(additional)) => additional,
        _ => Map::new(),
    };
    additional.insert(
        "locale".into(),
        json!(core.current_locale().map(|locale| locale.code.clone())),
    );

    let children_items = CartItem::query()
        .filter(CartItem::parent_id.eq(item.id))
        .order_by(CartItem::id)
        .get()
        .await?;
    let mut children = Vec::new();
    for child in &children_items {
        children.push(Box::pin(order_item_resource(child, Some(item))).await?);
    }

    Ok(json!({
        "product_id": item.product_id,
        "product_type": "Webkul\\Product\\Models\\Product",
        "sku": item.sku,
        "type": item.r#type,
        "name": item.name,
        "weight": decimal(&item.weight),
        "total_weight": decimal(&item.total_weight),
        "qty_ordered": qty_ordered,
        "price": decimal(&item.price),
        "price_incl_tax": decimal(&item.price_incl_tax),
        "base_price": decimal(&item.base_price),
        "base_price_incl_tax": decimal(&item.base_price_incl_tax),
        "total": decimal(&item.total),
        "total_incl_tax": decimal(&item.total_incl_tax),
        "base_total": decimal(&item.base_total),
        "base_total_incl_tax": decimal(&item.base_total_incl_tax),
        "tax_percent": optional_decimal(item.tax_percent.as_ref()),
        "tax_amount": optional_decimal(item.tax_amount.as_ref()),
        "base_tax_amount": optional_decimal(item.base_tax_amount.as_ref()),
        "tax_category_id": item.tax_category_id,
        "discount_percent": decimal(&item.discount_percent),
        "discount_amount": decimal(&item.discount_amount),
        "base_discount_amount": decimal(&item.base_discount_amount),
        "additional": Value::Object(additional),
        "rma_return_period": resolve_rma_return_period(item).await?,
        "children": children,
    }))
}

/// `OrderItemResource::resolveRmaReturnPeriod`: the days the item may be returned in, when its
/// type takes returns and its product allows them, from its RMA rule or the default.
async fn resolve_rma_return_period(item: &CartItem) -> laravel::Result<Option<i64>> {
    let core = core::load().await?;

    let allowed = display(&core.config_data("sales.rma.setting.select_allowed_product_type"));
    let allowed: Vec<&str> = if allowed.is_empty() {
        Vec::new()
    } else {
        allowed.split(',').map(str::trim).collect()
    };

    let item_type = item.r#type.as_deref().unwrap_or_default();
    if allowed.is_empty() || !allowed.contains(&item_type) {
        return Ok(None);
    }

    let attribute_id = async |code: &str| -> laravel::Result<Option<u32>> {
        let ids: Vec<u32> = db::table("attributes")
            .filter(col("code").eq(code))
            .limit(1)
            .pluck("id")
            .await?;
        Ok(ids.first().copied())
    };

    let (Some(allow_rma_id), Some(rma_rule_id)) =
        (attribute_id("allow_rma").await?, attribute_id("rma_rule_id").await?)
    else {
        return Ok(None);
    };

    let allow_rma: Vec<Option<bool>> = db::table("product_attribute_values")
        .filter(col("product_id").eq(item.product_id))
        .filter(col("attribute_id").eq(allow_rma_id))
        .limit(1)
        .pluck("boolean_value")
        .await?;
    if allow_rma.first().copied().flatten() != Some(true) {
        return Ok(None);
    }

    let return_period: Vec<Option<i64>> = db::table("product_attribute_values")
        .join(
            "rma_rules",
            col("product_attribute_values.integer_value").eq(col("rma_rules.id")),
        )
        .filter(col("rma_rules.status").eq(true))
        .filter(col("product_attribute_values.product_id").eq(item.product_id))
        .filter(col("product_attribute_values.attribute_id").eq(rma_rule_id))
        .limit(1)
        .pluck("rma_rules.return_period")
        .await?;

    Ok(Some(match return_period.first().copied().flatten() {
        Some(period) => period,
        None => crate::product::data::to_number(&core.config_data("sales.rma.setting.default_allow_days"))
            .map_or(0, |days| days.trunc() as i64),
    }))
}
