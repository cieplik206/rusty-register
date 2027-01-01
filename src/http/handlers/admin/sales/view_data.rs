//! The order, invoice, shipment and refund models as the admin sales views read them: their
//! attributes, the accessors and relations the Blade templates reach for, and the answers of the
//! model methods they call (`canShip()`, `getTypeInstance()->getOrderedItem($item)`, ...).

use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::models::customer::{Customer, CustomerGroup};
use crate::models::inventory::InventorySource;
use crate::models::product::{Product, ProductImage, ProductInventory};
use crate::models::sales::{
    Invoice, InvoiceItem, Order, OrderAddress, OrderComment, OrderItem, OrderPayment, Refund, RefundItem, Shipment,
    ShipmentItem,
};
use crate::rma::helper as rma;
use crate::support::core;
use crate::support::storage;
use crate::support::translator::trans;
use crate::support::views::countries::share_countries;

const CONFIGURABLE: &str = "configurable";

fn attributes(model: &impl Serialize) -> laravel::Result<Map<String, Value>> {
    match serde_json::to_value(model)? {
        Value::Object(attributes) => Ok(attributes),
        _ => Ok(Map::new()),
    }
}

/// `$product`, with `base_image_url` (its first image's URL), `images` and
/// `inventory_source_qtys`.
pub async fn product_data(product_id: Option<u32>) -> laravel::Result<Value> {
    let Some(product) = (match product_id {
        Some(id) => Product::find(id).await?,
        None => None,
    }) else {
        return Ok(Value::Null);
    };

    let rows = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position.asc())
        .get()
        .await?;
    let mut base_image = Value::Null;
    if let Some(image) = rows.first() {
        base_image = crate::product::media_variants::admin_preview_url(image.id, &image.path)
            .await?
            .into();
    }
    let images: Vec<Value> = rows
        .into_iter()
        .map(|image| {
            let url = storage::url(&image.path);
            let mut data = attributes(&image).unwrap_or_default();
            data.insert("url".to_owned(), url.into());

            Value::Object(data)
        })
        .collect();

    // `$product->inventory_source_qty($id)`: the product's stock summed per inventory source.
    let mut inventory_source_qtys = Map::new();
    for inventory in ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .get()
        .await?
    {
        let key = inventory.inventory_source_id.to_string();
        let qty = inventory_source_qtys
            .get(&key)
            .and_then(Value::as_i64)
            .unwrap_or_default();
        inventory_source_qtys.insert(key, (qty + i64::from(inventory.qty)).into());
    }

    let mut data = attributes(&product)?;
    data.insert("inventory_source_qtys".to_owned(), Value::Object(inventory_source_qtys));
    data.insert("base_image_url".to_owned(), base_image);
    data.insert("images".to_owned(), Value::Array(images));

    Ok(Value::Object(data))
}

/// An order item, with its `product`, the quantities left to act on, and what the RMA helper says
/// of it.
async fn order_item_data(item: &OrderItem) -> laravel::Result<Value> {
    let mut data = attributes(item)?;

    data.insert("product".to_owned(), product_data(item.product_id).await?);
    data.insert("qty_to_ship".to_owned(), item.qty_to_ship().into());
    data.insert("qty_to_invoice".to_owned(), item.qty_to_invoice().into());
    data.insert("qty_to_refund".to_owned(), item.qty_to_refund().into());

    let (qty, message) = rma::remaining_qty_after_rma(item.id).await?;
    data.insert(
        "rma_remaining_qty".to_owned(),
        json!({ "qty": qty, "message": message }),
    );
    data.insert(
        "can_refund_after_rma".to_owned(),
        rma::can_refund_after_rma(item.id).await?.into(),
    );

    let ordered_item = if item.r#type.as_deref() == Some(CONFIGURABLE) {
        match OrderItem::query()
            .filter(OrderItem::parent_id.eq(Some(item.id)))
            .first()
            .await?
        {
            Some(child) => ordered_item_data(&child, child.product_id).await?,
            None => Value::Null,
        }
    } else {
        ordered_item_data(item, item.product_id).await?
    };
    data.insert("ordered_item".to_owned(), ordered_item);

    Ok(Value::Object(data))
}

/// `$item->getTypeInstance()->getOrderedItem($item)`, as the views read it.
async fn ordered_item_data(item: &impl Serialize, product_id: Option<u32>) -> laravel::Result<Value> {
    let mut data = attributes(item)?;
    data.insert("product".to_owned(), product_data(product_id).await?);

    Ok(Value::Object(data))
}

/// The `type` of an order item, which `getTypeInstance()` resolves the product type from.
async fn order_item_type(order_item_id: Option<u32>) -> laravel::Result<Option<String>> {
    Ok(match order_item_id {
        Some(id) => OrderItem::find(id).await?.and_then(|order_item| order_item.r#type),
        None => None,
    })
}

/// An invoice, shipment or refund item, with its `product` and its ordered item (its child for a
/// configurable product, as `$this->order_item->getTypeInstance()` decides).
async fn document_item_data(
    item: &impl Serialize,
    product_id: Option<u32>,
    product_type: Option<String>,
    child: Option<(Value, Option<u32>)>,
) -> laravel::Result<Value> {
    let mut data = attributes(item)?;
    data.insert("product".to_owned(), product_data(product_id).await?);

    let ordered_item = match (product_type.as_deref(), child) {
        (Some(CONFIGURABLE), Some((child, child_product_id))) => {
            let mut child = match child {
                Value::Object(child) => child,
                _ => Map::new(),
            };
            child.insert("product".to_owned(), product_data(child_product_id).await?);
            Value::Object(child)
        }
        (Some(CONFIGURABLE), None) => Value::Null,
        _ => Value::Object(data.clone()),
    };
    data.insert("ordered_item".to_owned(), ordered_item);

    Ok(Value::Object(data))
}

/// An order address with its `name` accessor.
fn address_data(address: Option<OrderAddress>) -> laravel::Result<Value> {
    let Some(address) = address else {
        return Ok(Value::Null);
    };

    let name = format!("{} {}", address.first_name, address.last_name);

    let mut data = attributes(&address)?;
    data.insert("name".to_owned(), name.into());

    Ok(Value::Object(data))
}

async fn order_address(order_id: u32, address_type: &str) -> laravel::Result<Value> {
    address_data(
        OrderAddress::query()
            .filter(OrderAddress::order_id.eq(order_id))
            .filter(OrderAddress::address_type.eq(address_type))
            .first()
            .await?,
    )
}

/// The order with what the order, invoice, shipment and refund views read of it.
pub async fn order_data(order: &Order) -> laravel::Result<Value> {
    let mut data = attributes(order)?;

    data.insert("customer_full_name".to_owned(), order.customer_full_name().into());
    data.insert("status_label".to_owned(), order.status_label().into());
    data.insert(
        "base_total_due".to_owned(),
        serde_json::to_value(order.base_total_due().await?)?,
    );
    data.insert("total_due".to_owned(), serde_json::to_value(order.total_due().await?)?);
    data.insert(
        "billing_address".to_owned(),
        order_address(order.id, OrderAddress::ADDRESS_TYPE_BILLING).await?,
    );
    data.insert(
        "shipping_address".to_owned(),
        order_address(order.id, OrderAddress::ADDRESS_TYPE_SHIPPING).await?,
    );

    let payment = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?;
    let additional_details = match &payment {
        Some(payment) => crate::payment::additional_details(&payment.method).await?,
        None => json!([]),
    };
    // The method's configured title, else the one the order was placed with: an order keeps the
    // name of a method whose package is since disabled or removed.
    let payment_title = payment.as_ref().map(|payment| {
        crate::payment::display_title(&core::current(), &payment.method, payment.method_title.as_deref())
    });
    data.insert("payment".to_owned(), serde_json::to_value(payment)?);
    data.insert("payment_title".to_owned(), json!(payment_title));
    data.insert("payment_additional_details".to_owned(), additional_details);

    let customer = match order.customer_id {
        Some(id) => Customer::find(id).await?,
        None => None,
    };
    let customer = match customer {
        Some(customer) => {
            let group = match customer.customer_group_id {
                Some(id) => CustomerGroup::find(id).await?,
                None => None,
            };
            let mut customer_data = attributes(&customer)?;
            customer_data.insert("group".to_owned(), serde_json::to_value(group)?);
            Value::Object(customer_data)
        }
        None => Value::Null,
    };
    data.insert("customer".to_owned(), customer);

    let inventory_sources = match order.channel_id {
        Some(channel_id) => {
            InventorySource::query()
                .join(
                    "channel_inventory_sources",
                    laravel::db::col("channel_inventory_sources.inventory_source_id")
                        .eq(laravel::db::col("inventory_sources.id")),
                )
                .filter(laravel::db::col("channel_inventory_sources.channel_id").eq(channel_id))
                .get()
                .await?
        }
        None => Vec::new(),
    };
    data.insert(
        "channel".to_owned(),
        json!({ "id": order.channel_id, "inventory_sources": inventory_sources }),
    );

    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .get()
        .await?;

    let mut has_customer_restricted_item = false;
    let mut items_data = Vec::with_capacity(items.len());
    for item in &items {
        has_customer_restricted_item |= !item.is_cancelable_by_customer().await?;
        items_data.push(order_item_data(item).await?);
    }
    data.insert("items".to_owned(), Value::Array(items_data));
    data.insert(
        "has_customer_restricted_item".to_owned(),
        has_customer_restricted_item.into(),
    );

    let customer_full_name = order.customer_full_name();

    let invoices = Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .get()
        .await?;
    data.insert("invoices".to_owned(), serde_json::to_value(invoices)?);

    let shipments = Shipment::query().filter(Shipment::order_id.eq(order.id)).get().await?;
    data.insert("shipments".to_owned(), serde_json::to_value(shipments)?);

    let refunds: Vec<Value> = Refund::query()
        .filter(Refund::order_id.eq(Some(order.id)))
        .get()
        .await?
        .iter()
        .map(|refund| {
            let mut refund = attributes(refund).unwrap_or_default();
            refund.insert("order".to_owned(), json!({ "customer_full_name": customer_full_name }));
            Value::Object(refund)
        })
        .collect();
    data.insert("refunds".to_owned(), Value::Array(refunds));

    let comments = OrderComment::query()
        .filter(OrderComment::order_id.eq(Some(order.id)))
        .order_by(OrderComment::id.desc())
        .get()
        .await?;
    data.insert("comments".to_owned(), serde_json::to_value(comments)?);

    data.insert(
        "can_cancel_forced".to_owned(),
        order.can_cancel_forced(true).await?.into(),
    );
    data.insert("can_invoice".to_owned(), order.can_invoice().await?.into());
    data.insert("can_refund".to_owned(), order.can_refund().await?.into());
    data.insert("can_reorder".to_owned(), order.can_reorder().await?.into());
    data.insert("can_ship".to_owned(), order.can_ship().await?.into());
    data.insert(
        "have_stockable_items".to_owned(),
        order.have_stockable_items().await?.into(),
    );

    Ok(Value::Object(data))
}

/// `$invoice->status_label`, in the panel's language, and `$invoice->status_label_class`.
fn invoice_status(state: &str) -> (String, &'static str) {
    let (key, class) = match state {
        Invoice::STATUS_PENDING => ("invoices.index.datagrid.pending", "label-pending"),
        Invoice::STATUS_PENDING_PAYMENT => ("orders.view.pending-payment", "label-pending"),
        Invoice::STATUS_PAID => ("invoices.index.datagrid.paid", "label-active"),
        Invoice::STATUS_OVERDUE => ("invoices.index.datagrid.overdue", "label-canceled"),
        Invoice::STATUS_REFUNDED => ("orders.view.refunded", "label-canceled"),
        other => return (other.to_owned(), ""),
    };

    (trans(&format!("admin::app.sales.{key}"), &[]), class)
}

/// The invoice with its `order`, its top-level `items` and its status label.
pub async fn invoice_data(invoice: &Invoice) -> laravel::Result<Value> {
    let mut data = attributes(invoice)?;

    let state = invoice.state.clone().unwrap_or_default();
    let (label, class) = invoice_status(&state);
    data.insert("status_label".to_owned(), label.into());
    data.insert("status_label_class".to_owned(), class.into());

    let order = match invoice.order_id {
        Some(id) => Order::find(id).await?,
        None => None,
    };
    data.insert(
        "order".to_owned(),
        match &order {
            Some(order) => order_data(order).await?,
            None => Value::Null,
        },
    );

    let mut items = Vec::new();
    for item in InvoiceItem::query()
        .filter(InvoiceItem::invoice_id.eq(Some(invoice.id)))
        .filter(InvoiceItem::parent_id.is_null())
        .get()
        .await?
    {
        let child = InvoiceItem::query()
            .filter(InvoiceItem::parent_id.eq(Some(item.id)))
            .first()
            .await?
            .map(|child| (serde_json::to_value(&child).unwrap_or_default(), child.product_id));

        items.push(
            document_item_data(
                &item,
                item.product_id,
                order_item_type(item.order_item_id).await?,
                child,
            )
            .await?,
        );
    }
    data.insert("items".to_owned(), Value::Array(items));

    Ok(Value::Object(data))
}

/// The shipment with its `order`, its `items` and its `inventory_source`.
pub async fn shipment_data(shipment: &Shipment) -> laravel::Result<Value> {
    let mut data = attributes(shipment)?;

    let order = Order::find_or_fail(shipment.order_id).await?;
    data.insert("order".to_owned(), order_data(&order).await?);

    let inventory_source = match shipment.inventory_source_id {
        Some(id) => InventorySource::find(id).await?,
        None => None,
    };
    data.insert("inventory_source".to_owned(), serde_json::to_value(inventory_source)?);

    let mut items = Vec::new();
    for item in ShipmentItem::query()
        .filter(ShipmentItem::shipment_id.eq(shipment.id))
        .get()
        .await?
    {
        items.push(document_item_data(&item, item.product_id, order_item_type(item.order_item_id).await?, None).await?);
    }
    data.insert("items".to_owned(), Value::Array(items));

    Ok(Value::Object(data))
}

/// The refund with its `order` and its top-level `items`.
pub async fn refund_data(refund: &Refund) -> laravel::Result<Value> {
    let mut data = attributes(refund)?;

    let order = match refund.order_id {
        Some(id) => Order::find(id).await?,
        None => None,
    };
    data.insert(
        "order".to_owned(),
        match &order {
            Some(order) => order_data(order).await?,
            None => Value::Null,
        },
    );

    let mut items = Vec::new();
    for item in RefundItem::query()
        .filter(RefundItem::refund_id.eq(Some(refund.id)))
        .filter(RefundItem::parent_id.is_null())
        .get()
        .await?
    {
        let child = RefundItem::query()
            .filter(RefundItem::parent_id.eq(Some(item.id)))
            .first()
            .await?
            .map(|child| (serde_json::to_value(&child).unwrap_or_default(), child.product_id));

        items.push(
            document_item_data(
                &item,
                item.product_id,
                order_item_type(item.order_item_id).await?,
                child,
            )
            .await?,
        );
    }
    data.insert("items".to_owned(), Value::Array(items));

    Ok(Value::Object(data))
}

/// Loads what the address partial's `core()->countryName()` reads.
pub async fn load_countries() -> laravel::Result<()> {
    share_countries().await
}

/// `core()->getGuestCustomerGroup()`, which the order page names a guest's group by.
pub async fn load_guest_customer_group() -> laravel::Result<()> {
    let group = CustomerGroup::query()
        .filter(CustomerGroup::code.eq("guest"))
        .first()
        .await?;

    core::load()
        .await?
        .set_view_data("getGuestCustomerGroup", serde_json::to_value(group)?);

    Ok(())
}
