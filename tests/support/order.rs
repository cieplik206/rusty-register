//! Port of `packages/Webkul/Sales/tests/Concerns/OrderTestBench.php`: orders with their payment,
//! addresses and items, and invoicing and shipping them through the sales pipelines.

use app::models::customer::Customer;
use app::models::product::Product;
use app::models::sales::{Invoice, Order, OrderAddress, OrderItem, OrderPayment, Shipment};
use app::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use app::sales::shipments::{self, NewShipment, NewShipmentItems};
use app::support::faker::safe_email;
use laravel::db::{self, Values, col};
use laravel::model::create;
use laravel::numeric::Decimal;
use serde_json::{Value, json};

use super::product::{decimal, default_channel};
use super::{fake, is_empty, json_values, merge};

/// `$defaultOrderItemPrice`: the unit price an order item carries when neither the item nor its
/// product names one.
pub const DEFAULT_ORDER_ITEM_PRICE: f64 = 100.0;

/// One entry of the `$items` an order is created with: the attributes of the item, and the real
/// product PHP passes under its `product` key.
#[derive(Clone, Debug, Default)]
pub struct OrderItemEntry {
    pub product: Option<Product>,
    pub attributes: Value,
}

impl OrderItemEntry {
    /// `['product' => $product]`.
    pub fn of(product: Product) -> Self {
        Self {
            product: Some(product),
            attributes: json!({}),
        }
    }

    /// `['product' => $product, ...$attributes]`.
    pub fn with(product: Option<Product>, attributes: Value) -> Self {
        Self { product, attributes }
    }
}

/// `createOrder($attributes, $items, $customer)`: an order for the customer, a new one when `None`,
/// with a payment, both addresses and one item per entry. `payment_method` is taken from the
/// attributes. PHP defaults the items to one item with no attributes, `vec![OrderItemEntry::default()]`.
pub async fn create_order(
    attributes: Value,
    items: Vec<OrderItemEntry>,
    customer: Option<Customer>,
) -> laravel::Result<Order> {
    let customer = match customer {
        Some(customer) => customer,
        None => Customer::factory().create().await?,
    };

    build_order(
        merge(
            json!({
                "is_guest": false,
                "customer_id": customer.id,
                "customer_email": customer.email,
                "customer_first_name": customer.first_name,
                "customer_last_name": customer.last_name,
            }),
            attributes,
        ),
        items,
    )
    .await
}

/// `createGuestOrder($attributes, $items)`: a guest order with a payment, both addresses and one
/// item per entry.
pub async fn create_guest_order(attributes: Value, items: Vec<OrderItemEntry>) -> laravel::Result<Order> {
    let (email, first_name, last_name) = fake(|fake| (safe_email(fake), fake.first_name(), fake.last_name()));

    build_order(
        merge(
            json!({
                "is_guest": true,
                "customer_id": null,
                "customer_email": email,
                "customer_first_name": first_name,
                "customer_last_name": last_name,
            }),
            attributes,
        ),
        items,
    )
    .await
}

/// `createOrderItem($order, $attributes)`: an item of the order, taking sku, name, type, price and
/// weight from the entry's product when it has one.
pub async fn create_order_item(order: &Order, entry: OrderItemEntry) -> laravel::Result<OrderItem> {
    let OrderItemEntry { product, attributes } = entry;

    let qty = attributes.get("qty_ordered").and_then(Value::as_i64).unwrap_or(1) as i32;

    let price = match attributes.get("price").and_then(number) {
        Some(price) => price,
        None => match &product {
            Some(product) => number(&product.attribute_value("price").await?).unwrap_or(DEFAULT_ORDER_ITEM_PRICE),
            None => DEFAULT_ORDER_ITEM_PRICE,
        },
    };

    let weight = match &product {
        Some(product) => number(&product.attribute_value("weight").await?).unwrap_or(0.0),
        None => 0.0,
    };

    let name = match &product {
        Some(product) => product.attribute_value("name").await?.as_str().map(str::to_owned),
        None => None,
    };
    let name = name.unwrap_or_else(|| fake(|fake| fake.words(3)));
    let sku = match &product {
        Some(product) => product.sku.clone(),
        None => fake(|fake| fake.uuid().to_string()),
    };
    let r#type = product
        .as_ref()
        .map_or("simple".to_owned(), |product| product.r#type.clone());
    let product_id = product.as_ref().map(|product| product.id);

    let total = price * f64::from(qty);

    let mut item = create!(OrderItem::factory() {
        order_id: order.id,
        product_id: product_id,
        sku: sku,
        r#type: r#type,
        name: name,
        qty_ordered: qty,
        price: decimal(price),
        base_price: decimal(price),
        price_incl_tax: decimal(price),
        base_price_incl_tax: decimal(price),
        total: decimal(total),
        base_total: decimal(total),
        total_incl_tax: decimal(total),
        base_total_incl_tax: decimal(total),
        weight: decimal(weight),
        total_weight: decimal(weight * f64::from(qty)),
        additional: json!({ "product_id": product_id, "quantity": qty }),
    })
    .await?;

    if !is_empty(&attributes) {
        item.update_values(json_values(&attributes)).await?;
    }

    Ok(item)
}

/// `invoiceOrder($order, $itemQuantities, $state, $orderState)`: the order invoiced through the
/// invoice pipeline, for the given `(order item id, quantity)` pairs or everything still open.
pub async fn invoice_order(
    order: &Order,
    item_quantities: Vec<(u32, i32)>,
    state: Option<&str>,
    order_state: Option<&str>,
) -> laravel::Result<Invoice> {
    let item_quantities = if item_quantities.is_empty() {
        top_level_items(order)
            .await?
            .iter()
            .map(|item| (item.id, item.qty_to_invoice()))
            .collect()
    } else {
        item_quantities
    };

    invoices::create(
        NewInvoice {
            order_id: order.id,
            invoice: NewInvoiceItems { items: item_quantities },
        },
        state,
        order_state,
    )
    .await
}

/// `shipOrder($order, $itemQuantities, $inventorySourceId)`: the order shipped through the shipment
/// pipeline from the source, the default channel's when `None`, for the given
/// `(order item id, quantity)` pairs or everything still unshipped.
pub async fn ship_order(
    order: &Order,
    item_quantities: Vec<(u32, i32)>,
    inventory_source_id: Option<u32>,
) -> laravel::Result<Shipment> {
    let inventory_source_id = match inventory_source_id {
        Some(id) => id,
        None => default_inventory_source_id().await?,
    };

    let item_quantities = if item_quantities.is_empty() {
        top_level_items(order)
            .await?
            .iter()
            .map(|item| (item.id, item.qty_to_ship()))
            .collect()
    } else {
        item_quantities
    };

    shipments::create(
        NewShipment {
            order_id: order.id,
            shipment: NewShipmentItems {
                source: inventory_source_id,
                carrier_title: "Free Shipping".into(),
                track_number: fake(|fake| fake.uuid().to_string()),
                items: item_quantities
                    .into_iter()
                    .map(|(item_id, qty)| (item_id, vec![(inventory_source_id, qty)]))
                    .collect(),
            },
            vendor_id: None,
        },
        None,
    )
    .await
}

/// `defaultInventorySourceId()`: the inventory source the default channel ships from.
pub async fn default_inventory_source_id() -> laravel::Result<u32> {
    let channel = default_channel().await?;

    db::table("channel_inventory_sources")
        .filter(col("channel_id").eq(channel.id))
        .order_by("inventory_source_id")
        .value::<u32>("inventory_source_id")
        .await?
        .ok_or_else(|| laravel::Error::msg("The default channel ships from no inventory source."))
}

/// `buildOrder($attributes, $items)`: the order, its payment, its items and its addresses, with the
/// totals the attributes leave out derived from the items.
async fn build_order(mut attributes: Value, items: Vec<OrderItemEntry>) -> laravel::Result<Order> {
    let payment_method = attributes
        .as_object_mut()
        .and_then(|attributes| attributes.remove("payment_method"))
        .and_then(|method| method.as_str().map(str::to_owned))
        .unwrap_or_else(|| "cashondelivery".into());

    let channel = default_channel().await?;
    let zero = Decimal::from(0);

    let mut order = create!(Order::factory() {
        status: Order::STATUS_PENDING,
        channel_id: channel.id,
        sub_total_invoiced: zero.clone(),
        base_sub_total_invoiced: zero.clone(),
        grand_total_invoiced: zero.clone(),
        base_grand_total_invoiced: zero.clone(),
        sub_total_refunded: zero.clone(),
        base_sub_total_refunded: zero.clone(),
        grand_total_refunded: zero.clone(),
        base_grand_total_refunded: zero,
    })
    .await?;

    if !is_empty(&attributes) {
        order.update_values(json_values(&attributes)).await?;
    }

    create!(OrderPayment::factory() {
        order_id: order.id,
        method: payment_method,
    })
    .await?;

    for item in items {
        create_order_item(&order, item).await?;
    }

    for address_type in [OrderAddress::ADDRESS_TYPE_BILLING, OrderAddress::ADDRESS_TYPE_SHIPPING] {
        create!(OrderAddress::factory() {
            order_id: order.id,
            customer_id: order.customer_id,
            email: order.customer_email.clone(),
            address_type: address_type,
        })
        .await?;
    }

    derive_order_totals(&mut order, &attributes).await?;

    order.refresh().await?;
    order.load(Order::items).await?;

    Ok(order)
}

/// `deriveOrderTotals($order, $attributes)`: the totals the caller left out, filled in so they add up
/// to the order's items.
async fn derive_order_totals(order: &mut Order, attributes: &Value) -> laravel::Result<()> {
    let items = top_level_items(order).await?;

    let sub_total: Decimal = items.iter().map(|item| &item.base_total).sum();
    let total_qty_ordered: i64 = items.iter().map(|item| i64::from(item.qty_ordered.unwrap_or(0))).sum();

    let counts = [
        ("total_item_count", items.len() as i64),
        ("total_qty_ordered", total_qty_ordered),
    ];
    let totals = [
        "sub_total",
        "base_sub_total",
        "sub_total_incl_tax",
        "base_sub_total_incl_tax",
        "grand_total",
        "base_grand_total",
    ];
    let left_out = |column: &str| attributes.get(column).is_none();

    let mut values = Values::new();
    let mut changed = false;

    for (column, count) in counts.into_iter().filter(|(column, _)| left_out(column)) {
        values = values.set(column, count);
        changed = true;
    }
    for column in totals.into_iter().filter(|column| left_out(column)) {
        values = values.set(column, sub_total.clone());
        changed = true;
    }

    if changed {
        order.update_values(values).await?;
    }

    Ok(())
}

/// `$order->items()->get()`: the order's items that are not the child of another.
async fn top_level_items(order: &Order) -> laravel::Result<Vec<OrderItem>> {
    OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .order_by(OrderItem::id)
        .get()
        .await
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}
