//! Purchases reserved with the system that owns the stock, before anybody may pay for them.
//!
//! A shop whose stock is sold elsewhere too registers one [`Authority`] from its service provider's
//! `register`. In the channels the authority covers, an order can only be placed from a reservation
//! it granted for exactly these products, and [`authorize_payment`] asks it once more before a
//! payment package may take money. Without an authority nothing here changes how orders are placed.
//!
//! The checkout runs its placement in the loop of an [`Admission`]. The first run ends where the order
//! would be created, the reservation is then stored and requested outside any transaction, and the
//! second run creates the order from it. What the authority did not answer stays in the database and is settled
//! by `reservations:reconcile`.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use laravel::container::Registrar;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::product::Product;
use crate::models::sales::OrderItem;
use crate::product::{data::to_number, types};
use crate::sales::exceptions::InsufficientInventory;
use crate::shipping;
use crate::support::translator::trans;

mod console;
mod settlement;
mod store;

pub use settlement::{Payment, authorize_payment, reconcile, reconcile_cart, reconcile_due, was_payable};
pub use store::{Overdue, Reservation, overdue};

pub type AuthorityFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The system that owns the stock and grants the reservations.
pub trait Authority: Send + Sync + 'static {
    /// Stored with every reservation, so it stays the same across releases.
    fn name(&self) -> &str;

    /// Whether the channel sells only what this authority reserved.
    fn covers<'a>(&'a self, channel_id: u32) -> AuthorityFuture<'a, laravel::Result<bool>>;

    /// How long a purchase may wait for its payment.
    fn term(&self) -> Duration;

    /// What the products among these that are sets consist of, for one set.
    fn sets<'a>(&'a self, _products: &'a [u32]) -> AuthorityFuture<'a, laravel::Result<BTreeMap<u32, Vec<Part>>>> {
        Box::pin(async { Ok(BTreeMap::new()) })
    }

    /// Reserves every line or none. Repeating the same purchase answers with its current state.
    fn reserve<'a>(&'a self, purchase: &'a Purchase) -> AuthorityFuture<'a, Result<Receipt, Failure>>;

    fn find<'a>(&'a self, id: &'a str) -> AuthorityFuture<'a, Result<Receipt, Failure>>;

    fn find_by_cart<'a>(&'a self, cart: &'a str) -> AuthorityFuture<'a, Result<Receipt, Failure>>;

    /// Changes the reservation. Repeating the same notice answers with the current state.
    fn notify<'a>(&'a self, id: &'a str, notice: &'a Notice) -> AuthorityFuture<'a, Result<Receipt, Failure>>;
}

/// A product in a set or in an order line, with its quantity there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Part {
    pub product_id: u32,
    pub qty: u32,
}

/// What is asked of the authority. It is stored before the first request and never changes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Purchase {
    /// Names this try at buying the cart.
    pub cart: String,
    /// In UTC, to the second.
    pub expires_at: String,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Line {
    pub id: String,
    pub sku: String,
    pub variant_id: String,
    pub qty: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Component {
    pub sku: String,
    pub variant_id: String,
    /// For one unit of the line.
    pub qty: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Held,
    Confirmed,
    Released,
    Expired,
    Issued,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Held => "held",
            Self::Confirmed => "confirmed",
            Self::Released => "released",
            Self::Expired => "expired",
            Self::Issued => "issued",
        }
    }

    fn is_final(self) -> bool {
        matches!(self, Self::Released | Self::Expired | Self::Issued)
    }
}

/// The state of a reservation as the authority answered it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Receipt {
    pub id: String,
    pub cart: String,
    pub status: Status,
    pub version: i64,
    pub expires_at: String,
    pub order_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    /// The order is paid in full.
    Confirm,
    /// The operator finally refused to settle the whole purchase.
    Reject,
    Cancel,
    Expire,
}

impl Event {
    fn as_str(self) -> &'static str {
        match self {
            Self::Confirm => "confirm",
            Self::Reject => "reject",
            Self::Cancel => "cancel",
            Self::Expire => "expire",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Notice {
    pub reference: String,
    pub version: i64,
    pub event: Event,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The authority answered with this code. Nothing was changed by the request.
    Refused(String),
    /// No answer, or none that proves anything. The request may have been carried out.
    Unknown(String),
}

#[derive(Default)]
pub(crate) struct Authorities(RwLock<Option<Arc<dyn Authority>>>);

/// Registers the authority of the application from a service provider's `register`.
///
/// # Panics
///
/// Panics when the application does not install [`crate::RustyRegisterServiceProvider`].
pub fn register(app: &Registrar, authority: Arc<dyn Authority>) {
    *app.config()
        .get::<Authorities>()
        .expect("RustyRegisterServiceProvider sets up the stock authority")
        .0
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(authority);
}

fn authority() -> Option<Arc<dyn Authority>> {
    laravel::config()
        .get::<Authorities>()?
        .0
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

async fn covering(channel_id: u32) -> laravel::Result<Option<Arc<dyn Authority>>> {
    match authority() {
        Some(authority) if authority.covers(channel_id).await? => Ok(Some(authority)),
        _ => Ok(None),
    }
}

/// Whether the channel sells only what its stock authority reserved.
pub async fn covers(channel_id: u32) -> laravel::Result<bool> {
    Ok(covering(channel_id).await?.is_some())
}

/// Why a purchase cannot be reserved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
    OutOfStock,
    /// The authority knows another composition or assignment of a product.
    Mismatch,
    /// No authority answered, so nothing may be promised.
    Unavailable,
    /// An earlier try at buying this cart has not been settled yet.
    Settling,
    /// The payment settles after any term the authority grants.
    PaymentMethod,
    /// A line this shop cannot reserve unit by unit.
    Unsupported,
}

impl Reason {
    pub fn code(self) -> &'static str {
        match self {
            Self::OutOfStock => "out_of_stock",
            Self::Mismatch => "reservation_mismatch",
            Self::Unavailable => "reservation_unavailable",
            Self::Settling => "reservation_settling",
            Self::PaymentMethod => "reservation_payment_method",
            Self::Unsupported => "reservation_unsupported",
        }
    }

    pub fn message(self) -> String {
        let key = match self {
            Self::OutOfStock => "shop::app.checkout.cart.inventory-warning",
            Self::Mismatch => "shop::app.checkout.reservation.mismatch",
            Self::Unavailable => "shop::app.checkout.reservation.unavailable",
            Self::Settling => "shop::app.checkout.reservation.settling",
            Self::PaymentMethod => "shop::app.checkout.reservation.payment-method",
            Self::Unsupported => "shop::app.checkout.reservation.unsupported",
        };
        trans(key, &[])
    }

    fn of(code: &str) -> Self {
        match code {
            "insufficient_stock" => Self::OutOfStock,
            "bundle_changed" | "unmapped_checkout_line" | "unexpected_components" => Self::Mismatch,
            _ => Self::Unavailable,
        }
    }
}

/// The purchase was refused before an order existed.
#[derive(Debug, thiserror::Error)]
#[error("The purchase was not reserved: {detail}")]
pub struct Refused {
    pub reason: Reason,
    /// The authority's own code, or what this shop found.
    pub detail: String,
}

impl Refused {
    fn new(reason: Reason, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }
}

/// The order can only be created from a reservation, which an [`Admission`] obtains.
#[derive(Debug, thiserror::Error)]
#[error("This purchase has no granted stock reservation")]
struct Required(Box<Draft>);

/// Whether the error is about the reservation, so that trying to create the order again changes nothing.
pub(super) fn is_verdict(error: &laravel::Error) -> bool {
    error.downcast_ref::<Required>().is_some() || error.downcast_ref::<Refused>().is_some()
}

/// The purchase an order would be created from.
#[derive(Clone, Debug)]
struct Draft {
    cart_id: u32,
    channel_id: u32,
    offer: String,
    lines: Vec<Line>,
    /// The stock each line takes, in the order its order items will have.
    parts: Vec<Vec<Part>>,
    sets: BTreeMap<u32, Vec<Part>>,
}

/// A granted reservation an order is being created from.
pub(super) struct Claim {
    reservation_id: i64,
    draft: Draft,
    /// The order's data, its sets broken down into what leaves the warehouse.
    pub(super) data: Value,
}

/// Obtains the reservation a placement turns out to need.
///
/// ```no_run
/// # use rusty_register::sales::reservations::Admission;
/// # async fn place() -> laravel::Result<u32> { Ok(1) }
/// # async fn store() -> laravel::Result<u32> {
/// let mut admission = Admission::default();
/// loop {
///     // One transaction that creates the order, and leaves nothing behind when it fails.
///     let placed = place().await;
///     if !admission.again(&placed).await? {
///         return placed;
///     }
/// }
/// # }
/// ```
///
/// The authority is asked between two runs, so the loop may not be inside a transaction. A
/// reservation the second run did not use is given back.
#[derive(Default)]
pub struct Admission {
    held: Option<i64>,
    runs: u8,
}

impl Admission {
    /// Whether to place the order again, now that its reservation is granted. Fails with [`Refused`]
    /// when it is not.
    pub fn again<T>(
        &mut self,
        placed: &laravel::Result<T>,
    ) -> impl Future<Output = laravel::Result<bool>> + Send + use<'_, T> {
        let error = placed.as_ref().err();
        let draft = error
            .and_then(|error| error.downcast_ref::<Required>())
            .map(|required| required.0.clone());
        let short = error.is_some_and(|error| error.downcast_ref::<InsufficientInventory>().is_some());
        self.advance(draft, short)
    }

    async fn advance(&mut self, draft: Option<Box<Draft>>, short: bool) -> laravel::Result<bool> {
        if let Some(id) = self.held.take() {
            if let Err(error) = store::abandon(id).await {
                // The reconciliation finds a reservation without an order by itself.
                tracing::error!(
                    reservation = id,
                    "An unused reservation could not be given back: {error}"
                );
            }
            if draft.is_some() {
                return Err(Refused::new(Reason::Mismatch, "purchase_changed").into());
            }
            // The cart knows the stock of a set, and only the order finds its parts missing.
            if short {
                return Err(Refused::new(Reason::OutOfStock, "local_stock").into());
            }
        }
        let Some(draft) = draft else {
            return Ok(false);
        };
        self.runs += 1;
        if self.runs > 2 {
            return Err(Refused::new(Reason::Settling, "purchase_changed").into());
        }
        // Without a reservation the cart became an order meanwhile, which the next run finds.
        self.held = settlement::acquire(&draft).await?;
        Ok(true)
    }
}

/// The reservation the order of this data is created from, `None` where no authority is asked. The
/// cart is locked by the caller.
pub(super) async fn claim(data: &Value) -> laravel::Result<Option<Claim>> {
    let Some(channel_id) = id(&data["channel_id"]) else {
        return Ok(None);
    };
    let Some(authority) = covering(channel_id).await? else {
        return Ok(None);
    };
    let draft = draft(authority.as_ref(), channel_id, data).await?;
    let Some(reservation) = store::open_for_cart(draft.cart_id).await? else {
        return Err(Required(Box::new(draft)).into());
    };
    if !reservation.grants(&draft)? {
        return Err(Required(Box::new(draft)).into());
    }
    let data = break_down(data, &draft).await?;
    Ok(Some(Claim {
        reservation_id: reservation.id,
        draft,
        data,
    }))
}

impl Claim {
    /// Ties the order's items to the reservation, once each holds exactly what was granted.
    pub(super) async fn fulfil(&self, order_id: u32, items: &[u32]) -> laravel::Result<()> {
        let mut links = Vec::new();
        for (item_id, parts) in items.iter().zip(&self.draft.parts) {
            let children = OrderItem::query()
                .filter(OrderItem::parent_id.eq(*item_id))
                .order_by(OrderItem::id)
                .get()
                .await?;
            let stock = if children.is_empty() {
                vec![OrderItem::find_or_fail(*item_id).await?]
            } else {
                children
            };
            if stock.len() != parts.len() {
                return Err(Refused::new(Reason::Mismatch, "lines_changed").into());
            }
            for (item, part) in stock.iter().zip(parts) {
                if item.product_id != Some(part.product_id) || item.qty_reserved != i32::try_from(part.qty).ok() {
                    return Err(Refused::new(Reason::Mismatch, "local_reservation_differs").into());
                }
                links.push((*item_id, item.id));
            }
        }
        if items.len() != self.draft.parts.len() {
            return Err(Refused::new(Reason::Mismatch, "lines_changed").into());
        }
        store::link(self.reservation_id, order_id, &links).await
    }
}

/// The reservation as the REST API shows it in the order, `Null` when the order has none.
pub(crate) async fn of_order(order_id: u32) -> laravel::Result<Value> {
    store::document(order_id).await
}

/// Why the order must not be picked, packed or shipped: its reservation is not confirmed, or somebody
/// has to settle a difference first. Orders without a reservation are not its business.
pub async fn blocks_fulfillment(order_id: u32) -> laravel::Result<Option<&'static str>> {
    let Some(reservation) = store::of_order(order_id).await? else {
        return Ok(None);
    };
    Ok(match (reservation.review, reservation.state.as_str()) {
        (Some(_), _) => Some("reservation_review"),
        (None, "confirmed" | "issued") => None,
        _ => Some("reservation_unconfirmed"),
    })
}

/// Whether the authority still holds stock for the order, so it can only be given back as a whole.
pub(crate) async fn is_open(order_id: u32) -> laravel::Result<bool> {
    Ok(store::of_order(order_id).await?.is_some_and(|r| r.closed_at.is_none()))
}

fn id(value: &Value) -> Option<u32> {
    to_number(value)
        .filter(|id| *id >= 1.0 && *id <= f64::from(u32::MAX))
        .map(|id| id as u32)
}

fn unsupported(detail: &str) -> laravel::Error {
    Refused::new(Reason::Unsupported, detail).into()
}

const MAX_QTY: u32 = 1_000_000;

async fn draft(authority: &dyn Authority, channel_id: u32, data: &Value) -> laravel::Result<Draft> {
    let cart_id = id(&data["cart_id"]).ok_or_else(|| unsupported("cart_missing"))?;
    let method = data["payment"]["method"].as_str().unwrap_or_default();
    if crate::payment::is_offline(method) {
        return Err(Refused::new(Reason::PaymentMethod, "payment_settles_later").into());
    }
    if to_number(&data["grand_total"]).is_none_or(|total| total <= 0.0) {
        return Err(unsupported("nothing_to_pay"));
    }
    let items = data["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    if items.is_empty() || items.len() > 100 {
        return Err(unsupported("line_count"));
    }

    let sold: Vec<u32> = items.iter().filter_map(sold_product).collect();
    let sets = authority.sets(&sold).await?;
    let mut lines = Vec::new();
    let mut parts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let product_id = sold_product(item).ok_or_else(|| unsupported("product_missing"))?;
        let qty = quantity(&item["qty_ordered"])?;
        let product = Product::find(product_id)
            .await?
            .ok_or_else(|| unsupported("product_missing"))?;
        let children = item["children"].as_array().map(Vec::as_slice).unwrap_or_default();
        let (taken, composed) = if let Some(set) = sets.get(&product_id) {
            let taken = set
                .iter()
                .map(|part| {
                    let qty = part.qty.checked_mul(qty).filter(|qty| *qty <= MAX_QTY);
                    Ok(Part {
                        product_id: part.product_id,
                        qty: qty.ok_or_else(|| unsupported("quantity"))?,
                    })
                })
                .collect::<laravel::Result<Vec<_>>>()?;
            (taken, true)
        } else if item["type"] == "bundle" {
            let taken = children
                .iter()
                .map(|child| {
                    Ok(Part {
                        product_id: id(&child["product_id"]).ok_or_else(|| unsupported("product_missing"))?,
                        qty: quantity(&child["qty_ordered"])?,
                    })
                })
                .collect::<laravel::Result<Vec<_>>>()?;
            (taken, true)
        } else {
            (vec![Part { product_id, qty }], false)
        };
        let components = components(&taken, qty, composed).await?;
        lines.push(Line {
            id: format!("L{}", index + 1),
            sku: sku(&product)?,
            variant_id: format!("var_{product_id}"),
            qty,
            components,
        });
        parts.push(taken);
    }

    let mut totals: BTreeMap<u32, u64> = BTreeMap::new();
    for part in parts.iter().flatten() {
        *totals.entry(part.product_id).or_default() += u64::from(part.qty);
    }
    if totals.values().any(|total| *total > u64::from(MAX_QTY)) {
        return Err(unsupported("quantity"));
    }
    Ok(Draft {
        cart_id,
        channel_id,
        offer: offer(data),
        lines,
        parts,
        sets,
    })
}

/// The product that decides what is sold: the chosen variant of a configurable product.
fn sold_product(item: &Value) -> Option<u32> {
    id(if item["type"] == "configurable" {
        &item["children"][0]["product_id"]
    } else {
        &item["product_id"]
    })
}

fn quantity(value: &Value) -> laravel::Result<u32> {
    id(value)
        .filter(|qty| *qty <= MAX_QTY)
        .ok_or_else(|| unsupported("quantity"))
}

fn sku(product: &Product) -> laravel::Result<String> {
    if product.sku.trim().is_empty() || product.sku.chars().count() > 128 {
        return Err(unsupported("sku"));
    }
    Ok(product.sku.clone())
}

/// What one unit of a composed line consists of. Every part has to be stock this shop counts.
async fn components(taken: &[Part], qty: u32, composed: bool) -> laravel::Result<Vec<Component>> {
    if taken.is_empty() {
        return Err(unsupported("empty_set"));
    }
    let mut components: Vec<(u32, Component)> = Vec::new();
    for part in taken {
        let product = Product::find(part.product_id)
            .await?
            .ok_or_else(|| unsupported("product_missing"))?;
        if types::is_composite(&product.r#type)
            || !types::is_stockable(&product.r#type)
            || !super::manages_stock(&product).await?
        {
            return Err(unsupported("stock_not_counted"));
        }
        if part.qty % qty != 0 {
            return Err(unsupported("quantity"));
        }
        match components.iter_mut().find(|(id, _)| *id == part.product_id) {
            Some((_, component)) => component.qty += part.qty / qty,
            None => components.push((
                part.product_id,
                Component {
                    sku: sku(&product)?,
                    variant_id: format!("var_{}", part.product_id),
                    qty: part.qty / qty,
                },
            )),
        }
    }
    if components.len() > 100 {
        return Err(unsupported("line_count"));
    }
    Ok(if composed {
        components.into_iter().map(|(_, component)| component).collect()
    } else {
        Vec::new()
    })
}

/// What the customer agreed to. Another cart content, price, delivery or point is another purchase.
fn offer(data: &Value) -> String {
    let address = &data["shipping_address"];
    let point = shipping::registry::selection(data["shipping_method"].as_str(), &address["additional"])
        .and_then(|(_, choice)| choice.id);
    let items: Vec<Value> = data["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| {
            let children: Vec<_> = item["children"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|child| json!([child["product_id"], child["qty_ordered"]]))
                .collect();
            json!([
                item["product_id"],
                item["qty_ordered"],
                item["total_incl_tax"],
                item["discount_amount"],
                children
            ])
        })
        .collect();
    let recipient = ["first_name", "last_name", "address", "city", "postcode", "country"].map(|field| &address[field]);
    let agreed = json!([
        items,
        data["order_currency_code"],
        data["grand_total"],
        data["shipping_method"],
        data["shipping_amount_incl_tax"],
        data["payment"]["method"],
        recipient,
        point,
    ]);
    hex::encode(Sha256::digest(agreed.to_string()))
}

/// Sets become lines of parts, so reservations, shipments and returns count what leaves the
/// warehouse. The line keeps its name and price and the parts are free.
async fn break_down(data: &Value, draft: &Draft) -> laravel::Result<Value> {
    let mut data = data.clone();
    for (index, item) in data["items"].as_array_mut().into_iter().flatten().enumerate() {
        let Some(set) = sold_product(item).filter(|product| draft.sets.contains_key(product)) else {
            continue;
        };
        // Its parts may be for sale while the set itself is not.
        if !crate::inventory::holds::held(&[set]).await?.is_empty() {
            return Err(Refused::new(Reason::OutOfStock, "sale_held").into());
        }
        let locale = item["additional"]["locale"].clone();
        let mut children = Vec::new();
        for part in &draft.parts[index] {
            let product = Product::find_or_fail(part.product_id).await?;
            children.push(json!({
                "product_id": product.id, "product_type": item["product_type"], "sku": product.sku, "type": product.r#type,
                "name": product.attribute_value("name").await?, "qty_ordered": part.qty, "additional": {"locale": locale},
            }));
        }
        item["product_id"] = json!(set);
        item["sku"] = json!(draft.lines[index].sku);
        item["type"] = json!("bundle");
        item["children"] = json!(children);
    }
    Ok(data)
}

fn rfc3339(at: Timestamp) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}
