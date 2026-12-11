//! The order as the customer's order page reads it: its attributes, the accessors and relations
//! the Blade template reaches for, and the answers of the model methods it calls (`canCancel()`,
//! `canReorder()`, `haveStockableItems()`, `getTypeInstance()->getOrderedItem($item)`). View data
//! is plain JSON and the methods query the database, so the handler resolves them up front and
//! the converted template reads them as `order.can_cancel`, `item.ordered_item`, ...

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{Map, Value};

use crate::models::core::Channel;
use crate::models::eu_withdrawal::Withdrawal;
use crate::models::sales::{
    Invoice, InvoiceItem, Order, OrderAddress, OrderItem, OrderPayment, Refund, RefundItem, Shipment, ShipmentItem,
};
use crate::product::types;
use crate::support::core::{self, config::is_truthy};

fn attributes(model: &impl Serialize) -> laravel::Result<Map<String, Value>> {
    match serde_json::to_value(model)? {
        Value::Object(attributes) => Ok(attributes),
        _ => Ok(Map::new()),
    }
}

/// `$order->billing_address` / `shipping_address`, with the `name` accessor.
async fn address(order_id: u32, address_type: &str) -> laravel::Result<Value> {
    let Some(address) = OrderAddress::query()
        .filter(OrderAddress::order_id.eq(Some(order_id)))
        .filter(OrderAddress::address_type.eq(address_type))
        .first()
        .await?
    else {
        return Ok(Value::Null);
    };

    let mut data = attributes(&address)?;
    data.insert(
        "name".to_owned(),
        format!("{} {}", address.first_name, address.last_name).into(),
    );

    Ok(Value::Object(data))
}

/// `$item->getTypeInstance()->getOrderedItem($item)`: a configurable line answers with its
/// variant child, any other with itself.
fn ordered_item(item: &Map<String, Value>, item_type: Option<&str>, child: Option<Value>) -> Value {
    if types::has_variants(item_type.unwrap_or_default()) {
        return child.unwrap_or(Value::Null);
    }

    Value::Object(item.clone())
}

/// `$order->items`: its top-level items, each with its ordered item.
async fn order_items(order: &Order) -> laravel::Result<(Vec<Value>, bool)> {
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::id)
        .get()
        .await?;

    let mut data = Vec::new();
    let mut has_customer_restricted_item = false;

    for item in items.iter().filter(|item| item.parent_id.is_none()) {
        has_customer_restricted_item |= !item.is_cancelable_by_customer().await?;

        let child = items
            .iter()
            .find(|child| child.parent_id == Some(item.id))
            .map(serde_json::to_value)
            .transpose()?;

        let mut attributes = attributes(item)?;
        let ordered = ordered_item(&attributes, item.r#type.as_deref(), child);
        attributes.insert("ordered_item".to_owned(), ordered);
        data.push(Value::Object(attributes));
    }

    Ok((data, has_customer_restricted_item))
}

/// The type of each of the order's items, which an invoice or refund item answers
/// `getTypeInstance()` with (`$this->order_item->getTypeInstance()`).
async fn order_item_types(order: &Order) -> laravel::Result<HashMap<u32, Option<String>>> {
    Ok(OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .get()
        .await?
        .into_iter()
        .map(|item| (item.id, item.r#type))
        .collect())
}

/// An invoice's or refund's top-level `items`, each with its ordered item (`$item->child` for a
/// configurable line).
fn document_items<T: Serialize>(
    items: &[T],
    id: impl Fn(&T) -> u32,
    parent_id: impl Fn(&T) -> Option<u32>,
    order_item_id: impl Fn(&T) -> Option<u32>,
    item_types: &HashMap<u32, Option<String>>,
) -> laravel::Result<Vec<Value>> {
    let mut data = Vec::new();

    for item in items.iter().filter(|item| parent_id(item).is_none()) {
        let child = items
            .iter()
            .find(|child| parent_id(child) == Some(id(item)))
            .map(serde_json::to_value)
            .transpose()?;
        let item_type = order_item_id(item).and_then(|order_item_id| item_types.get(&order_item_id).cloned().flatten());

        let mut attributes = attributes(item)?;
        let ordered = ordered_item(&attributes, item_type.as_deref(), child);
        attributes.insert("ordered_item".to_owned(), ordered);
        data.push(Value::Object(attributes));
    }

    Ok(data)
}

async fn invoices(order: &Order, item_types: &HashMap<u32, Option<String>>) -> laravel::Result<Vec<Value>> {
    let mut data = Vec::new();

    for invoice in Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .order_by(Invoice::id)
        .get()
        .await?
    {
        let items = InvoiceItem::query()
            .filter(InvoiceItem::invoice_id.eq(Some(invoice.id)))
            .order_by(InvoiceItem::id)
            .get()
            .await?;

        let mut attributes = attributes(&invoice)?;
        attributes.insert(
            "items".to_owned(),
            Value::Array(document_items(
                &items,
                |item| item.id,
                |item| item.parent_id,
                |item| item.order_item_id,
                item_types,
            )?),
        );
        data.push(Value::Object(attributes));
    }

    Ok(data)
}

async fn shipments(order: &Order) -> laravel::Result<Vec<Value>> {
    let mut data = Vec::new();

    for shipment in Shipment::query()
        .filter(Shipment::order_id.eq(order.id))
        .order_by(Shipment::id)
        .get()
        .await?
    {
        let items = ShipmentItem::query()
            .filter(ShipmentItem::shipment_id.eq(shipment.id))
            .order_by(ShipmentItem::id)
            .get()
            .await?;

        let mut attributes = attributes(&shipment)?;
        attributes.insert("items".to_owned(), serde_json::to_value(items)?);
        data.push(Value::Object(attributes));
    }

    Ok(data)
}

async fn refunds(order: &Order, item_types: &HashMap<u32, Option<String>>) -> laravel::Result<Vec<Value>> {
    let mut data = Vec::new();

    for refund in Refund::query()
        .filter(Refund::order_id.eq(Some(order.id)))
        .order_by(Refund::id)
        .get()
        .await?
    {
        let items = RefundItem::query()
            .filter(RefundItem::refund_id.eq(Some(refund.id)))
            .order_by(RefundItem::id)
            .get()
            .await?;

        let mut attributes = attributes(&refund)?;
        attributes.insert(
            "items".to_owned(),
            Value::Array(document_items(
                &items,
                |item| item.id,
                |item| item.parent_id,
                |item| item.order_item_id,
                item_types,
            )?),
        );
        data.push(Value::Object(attributes));
    }

    Ok(data)
}

/// The order as `shop::customers.account.orders.view` and the EU withdrawal button read it.
pub async fn order_data(order: &Order) -> laravel::Result<Value> {
    let mut data = attributes(order)?;

    data.insert("status_label".to_owned(), order.status_label().into());
    data.insert("total_due".to_owned(), serde_json::to_value(order.total_due().await?)?);
    data.insert(
        "billing_address".to_owned(),
        address(order.id, OrderAddress::ADDRESS_TYPE_BILLING).await?,
    );
    data.insert(
        "shipping_address".to_owned(),
        address(order.id, OrderAddress::ADDRESS_TYPE_SHIPPING).await?,
    );

    let payment = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?;
    data.insert("payment".to_owned(), serde_json::to_value(payment)?);

    let channel = match order.channel_id {
        Some(id) => Channel::find(id).await?,
        None => None,
    };
    let channel_code = channel.as_ref().map(|channel| channel.code.clone());
    data.insert("channel".to_owned(), serde_json::to_value(channel)?);

    let (items, has_customer_restricted_item) = order_items(order).await?;
    data.insert("items".to_owned(), Value::Array(items));
    data.insert(
        "has_customer_restricted_item".to_owned(),
        has_customer_restricted_item.into(),
    );

    let item_types = order_item_types(order).await?;
    data.insert("invoices".to_owned(), Value::Array(invoices(order, &item_types).await?));
    data.insert("shipments".to_owned(), Value::Array(shipments(order).await?));
    data.insert("refunds".to_owned(), Value::Array(refunds(order, &item_types).await?));

    data.insert("can_cancel".to_owned(), order.can_cancel().await?.into());
    data.insert("can_reorder".to_owned(), order.can_reorder().await?.into());
    data.insert(
        "have_stockable_items".to_owned(),
        order.have_stockable_items().await?.into(),
    );

    let withdrawal_enabled = is_truthy(&core::current().config_data_in(
        "sales.eu_withdrawal.general.enabled",
        channel_code.as_deref(),
        None,
    ));
    let existing_withdrawal = if withdrawal_enabled {
        Withdrawal::query()
            .filter(Withdrawal::order_id.eq(order.id))
            .first()
            .await?
    } else {
        None
    };
    data.insert(
        "existing_withdrawal".to_owned(),
        serde_json::to_value(existing_withdrawal)?,
    );

    Ok(Value::Object(data))
}

/// The order as the order mails read it: its attributes with `customer_full_name`, its addresses
/// (with their `name`), its `payment` and its top-level `items`, each with its ordered item.
pub async fn order_mail_data(order: &Order) -> laravel::Result<Value> {
    let mut data = attributes(order)?;

    data.insert("customer_full_name".to_owned(), order.customer_full_name().into());
    data.insert(
        "billing_address".to_owned(),
        address(order.id, OrderAddress::ADDRESS_TYPE_BILLING).await?,
    );
    data.insert(
        "shipping_address".to_owned(),
        address(order.id, OrderAddress::ADDRESS_TYPE_SHIPPING).await?,
    );

    let payment = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?;
    data.insert("payment".to_owned(), serde_json::to_value(payment)?);

    let (items, _) = order_items(order).await?;
    data.insert("items".to_owned(), Value::Array(items));

    Ok(Value::Object(data))
}

/// Adds current storefront links and thumbnails without replacing historical order item data.
pub async fn customer_order_data(order: &Order) -> laravel::Result<Value> {
    use crate::models::product::ProductFlat;

    let mut data = order_data(order).await?;
    let Some(channel) = data["channel"]["code"].as_str().map(str::to_owned) else {
        return Ok(data);
    };
    let Some(items) = data["items"].as_array_mut() else {
        return Ok(data);
    };
    let product_ids: Vec<u32> = items
        .iter()
        .filter_map(|item| item["product_id"].as_u64().and_then(|id| id.try_into().ok()))
        .collect();
    if product_ids.is_empty() {
        return Ok(data);
    }

    let locale = core::current().requested_locale_code_in_requested_channel();
    let products = ProductFlat::query()
        .filter(ProductFlat::product_id.is_in(&product_ids))
        .filter(ProductFlat::channel.eq(channel.as_str()))
        .filter(ProductFlat::locale.eq(locale.as_str()))
        .filter(ProductFlat::status.eq(true))
        .get()
        .await?;
    let mut cards = HashMap::new();
    for product in products {
        let image = match product.base_image.as_deref().filter(|path| !path.is_empty()) {
            Some(path) => Some(crate::image_cache::image_urls(path, None).await?),
            None => None,
        };
        let url_key = product
            .url_key
            .filter(|key| !key.is_empty() && product.visible_individually != Some(false));
        cards.insert(
            product.product_id,
            serde_json::json!({"url_key": url_key, "base_image": image}),
        );
    }
    for item in items {
        item["product"] = item["product_id"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .and_then(|id| cards.get(&id))
            .cloned()
            .unwrap_or(Value::Null);
    }
    Ok(data)
}

/// The invoice as its mail and `shop::customers.account.orders.pdf` read it: its top-level
/// `items` with their ordered item, and its `order` as [`order_mail_data`] gives it with the
/// payment's additional details, with the countries the addresses name loaded for
/// `core()->countryName()`.
pub async fn invoice_data(invoice: &Invoice) -> laravel::Result<Value> {
    core::current().load_countries().await?;

    let mut data = attributes(invoice)?;

    let order = match invoice.order_id {
        Some(order_id) => Order::find(order_id).await?,
        None => None,
    };

    let items = InvoiceItem::query()
        .filter(InvoiceItem::invoice_id.eq(Some(invoice.id)))
        .order_by(InvoiceItem::id)
        .get()
        .await?;
    let item_types = match &order {
        Some(order) => order_item_types(order).await?,
        None => HashMap::new(),
    };
    data.insert(
        "items".to_owned(),
        Value::Array(document_items(
            &items,
            |item| item.id,
            |item| item.parent_id,
            |item| item.order_item_id,
            &item_types,
        )?),
    );

    let Some(order) = order else {
        data.insert("order".to_owned(), Value::Null);

        return Ok(Value::Object(data));
    };

    let mut order_data = order_mail_data(&order).await?;
    let additional_details = match order_data["payment"]["method"].as_str() {
        Some(method) => crate::payment::additional_details(method).await?,
        None => Value::Array(Vec::new()),
    };
    order_data["payment_additional_details"] = additional_details;

    data.insert("order".to_owned(), order_data);

    Ok(Value::Object(data))
}

/// The refund as its mails read it: its attributes, its top-level `items` with their ordered
/// items and its `order` as [`order_mail_data`] gives it.
pub async fn refund_mail_data(refund: &Refund, order: &Order) -> laravel::Result<Value> {
    let items = RefundItem::query()
        .filter(RefundItem::refund_id.eq(Some(refund.id)))
        .order_by(RefundItem::id)
        .get()
        .await?;

    let mut data = attributes(refund)?;
    data.insert(
        "items".to_owned(),
        Value::Array(document_items(
            &items,
            |item| item.id,
            |item| item.parent_id,
            |item| item.order_item_id,
            &order_item_types(order).await?,
        )?),
    );
    data.insert("order".to_owned(), order_mail_data(order).await?);

    Ok(Value::Object(data))
}

/// The shipment as its mails read it: its attributes, every one of its `items` and its `order`.
pub async fn shipment_mail_data(shipment: &Shipment, order: &Order) -> laravel::Result<Value> {
    let items = ShipmentItem::query()
        .filter(ShipmentItem::shipment_id.eq(shipment.id))
        .order_by(ShipmentItem::id)
        .get()
        .await?;

    let mut data = attributes(shipment)?;
    data.insert("items".to_owned(), serde_json::to_value(items)?);
    data.insert("order".to_owned(), order_mail_data(order).await?);

    Ok(Value::Object(data))
}
