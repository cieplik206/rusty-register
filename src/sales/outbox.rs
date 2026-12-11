//! Transactional notifications of actual order changes. Each receiver gets a stable key across retries.
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use crate::models::sales::{Order, Shipment};
use laravel::container::Registrar;
use laravel::db;
use laravel::model::{model, update};
use laravel::time::{SignedDuration, Timestamp};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Created,
    StatusChanged,
    PaymentPosted,
    FirstHandover,
    External,
}

#[model(table = "order_events")]
pub struct Event {
    pub id: u32,
    pub order_id: u32,
    pub kind: String,
    pub source_key: Option<String>,
    pub payload: Value,
    pub occurred_at: Timestamp,
    pub expanded_at: Option<Timestamp>,
}
impl Event {
    pub fn event_kind(&self) -> Option<Kind> {
        match self.kind.as_str() {
            "created" => Some(Kind::Created),
            "status_changed" => Some(Kind::StatusChanged),
            "payment_posted" => Some(Kind::PaymentPosted),
            "first_handover" => Some(Kind::FirstHandover),
            "external" => Some(Kind::External),
            _ => None,
        }
    }
}
#[model(table = "order_event_deliveries")]
struct Pending {
    pub id: u32,
    pub event_id: u32,
    pub receiver: String,
    pub due_at: Timestamp,
    pub attempts: u32,
    pub lease: Option<String>,
    pub delivered_at: Option<Timestamp>,
    pub last_error: Option<String>,
}
pub struct Delivery {
    pub event: Event,
    pub idempotency_key: String,
}
pub type DeliveryFuture<'a> = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// Receiver names remain stable across releases. Implementations use the delivery key in the
/// destination when the side effect can survive a worker crash before the acknowledgement.
pub trait Receiver: Send + Sync + 'static {
    fn name(&self) -> &str;
    fn accepts(&self, kind: Kind) -> bool;
    fn delay(&self, _event: &Event) -> Duration {
        Duration::ZERO
    }
    fn deliver<'a>(&'a self, delivery: &'a Delivery) -> DeliveryFuture<'a>;
}

#[derive(Default)]
pub(crate) struct Receivers(RwLock<BTreeMap<String, Arc<dyn Receiver>>>);
pub fn register(app: &Registrar, receiver: Arc<dyn Receiver>) {
    let receivers = app
        .config()
        .get::<Receivers>()
        .expect("RustyRegisterServiceProvider sets up order receivers");
    receivers
        .0
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(receiver.name().to_owned(), receiver);
}
fn receivers() -> BTreeMap<String, Arc<dyn Receiver>> {
    laravel::config()
        .get::<Receivers>()
        .map(|r| r.0.read().unwrap_or_else(PoisonError::into_inner).clone())
        .unwrap_or_default()
}

pub async fn historical<T>(operation: impl AsyncFnOnce() -> laravel::Result<T>) -> laravel::Result<T> {
    db::transaction(async |tx| {
        let old = tx
            .query("SELECT coalesce(current_setting('rusty_register.historical',true),'off')")
            .scalar::<String>()
            .await?
            .unwrap_or_else(|| "off".into());
        tx.query("SET LOCAL rusty_register.historical = 'on'")
            .statement()
            .await?;
        let result = operation().await?;
        if old != "on" {
            tx.query("SET LOCAL rusty_register.historical = 'off'")
                .statement()
                .await?;
        }
        Ok(result)
    })
    .await
}

async fn is_historical(tx: &mut db::Transaction<'_>) -> laravel::Result<bool> {
    Ok(tx
        .query("SELECT coalesce(current_setting('rusty_register.historical',true),'off')")
        .scalar::<String>()
        .await?
        .as_deref()
        == Some("on"))
}

async fn require_order(id: u32) -> laravel::Result<()> {
    Order::query()
        .filter(Order::id.eq(id))
        .shared_lock()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    Ok(())
}

enum Handover<'a> {
    Local(u32),
    External(&'a str),
}

/// Report a physical handover confirmed for a local shipment.
pub async fn first_handover(order_id: u32, shipment_id: u32, occurred_at: Timestamp) -> laravel::Result<()> {
    handover(order_id, Handover::Local(shipment_id), occurred_at).await
}

/// Report a trusted carrier handover before a local shipment exists. The first report from
/// either source wins for the order. The host authenticates the source.
pub async fn external_first_handover(order_id: u32, reference: &str, occurred_at: Timestamp) -> laravel::Result<()> {
    handover(order_id, Handover::External(reference), occurred_at).await
}

async fn handover(order_id: u32, source: Handover<'_>, occurred_at: Timestamp) -> laravel::Result<()> {
    db::transaction(async |tx| {
        if is_historical(tx).await? {
            return Ok(());
        }
        let payload = match source {
            Handover::Local(id) => {
                if !Shipment::query()
                    .filter(Shipment::id.eq(id) & Shipment::order_id.eq(order_id))
                    .exists()
                    .await?
                {
                    return Err(laravel::abort(422));
                }
                json!({"shipment_id": id})
            }
            Handover::External(reference) => {
                let reference = reference.trim();
                if reference.is_empty() {
                    return Err(laravel::abort(422));
                }
                require_order(order_id).await?;
                json!({"reference": reference})
            }
        };
        db::table("order_events")
            .insert_or_ignore(
                db::Values::new()
                    .set("order_id", order_id)
                    .set("kind", "first_handover")
                    .set("source_key", format!("handover:{order_id}"))
                    .set("payload", payload)
                    .set("occurred_at", occurred_at),
            )
            .await?;
        Ok(())
    })
    .await
}

/// Append a trusted external fact about an order. Identical facts at the same topic/reference
/// preserve the first occurrence and timestamp. Conflicting replacements return HTTP 409.
pub async fn external(
    order_id: u32,
    topic: &str,
    reference: &str,
    payload: Value,
    occurred_at: Timestamp,
) -> laravel::Result<()> {
    db::transaction(async |tx| {
        if is_historical(tx).await? {
            return Ok(());
        }
        let topic = topic.trim();
        let reference = reference.trim();
        if topic.is_empty() || reference.is_empty() {
            return Err(laravel::abort(422));
        }
        require_order(order_id).await?;
        let identity = json!([order_id, topic, reference]).to_string();
        let key = format!("external:{}", hex::encode(Sha256::digest(identity.as_bytes())));
        let body = json!({"topic": topic, "reference": reference, "facts": payload});
        let inserted = db::table("order_events")
            .insert_or_ignore(
                db::Values::new()
                    .set("order_id", order_id)
                    .set("kind", "external")
                    .set("source_key", &key)
                    .set("payload", body.clone())
                    .set("occurred_at", occurred_at),
            )
            .await?;
        if inserted == 0 {
            let same = db::query!("SELECT payload = {body}::jsonb FROM order_events WHERE source_key = {key}")
                .scalar::<bool>()
                .await?;
            if same != Some(true) {
                return Err(laravel::abort_with(
                    409,
                    "Conflicting facts for this external reference.",
                ));
            }
        }
        Ok(())
    })
    .await
}

async fn expand(registry: &BTreeMap<String, Arc<dyn Receiver>>) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(event) = Event::query()
            .filter(Event::expanded_at.is_null())
            .order_by(Event::id)
            .lock_for_update()
            .skip_locked()
            .first()
            .await?
        else {
            return Ok(false);
        };
        if let Some(kind) = event.event_kind() {
            for (name, receiver) in registry.iter().filter(|(_, r)| r.accepts(kind)) {
                let delay = SignedDuration::try_from(receiver.delay(&event))
                    .map_err(|_| laravel::Error::msg("Invalid delivery delay"))?;
                let due = event.occurred_at.checked_add(delay)?;
                db::table("order_event_deliveries")
                    .insert_or_ignore(
                        db::Values::new()
                            .set("event_id", event.id)
                            .set("receiver", name.as_str())
                            .set("due_at", due),
                    )
                    .await?;
            }
        }
        update!(Event::query().filter(Event::id.eq(event.id)){expanded_at:laravel::now()}).await?;
        Ok(true)
    })
    .await
}

async fn claim() -> laravel::Result<Option<(Pending, String)>> {
    db::transaction(async |_| {
        let now = laravel::now().timestamp();
        let pending = Pending::query()
            .filter(Pending::delivered_at.is_null() & Pending::due_at.le(now))
            .order_by(Pending::due_at)
            .order_by(Pending::id)
            .lock_for_update()
            .skip_locked()
            .first()
            .await?;
        let Some(pending) = pending else {
            return Ok(None);
        };
        let token = laravel::str::random(32);
        let row = Pending::query().filter(Pending::id.eq(pending.id));
        update!(row {
            lease: token.clone(),
            due_at: now + SignedDuration::from_mins(10),
            attempts: pending.attempts + 1
        })
        .await?;
        Ok(Some((pending, token)))
    })
    .await
}

/// Expands up to `limit` events and attempts up to `limit` deliveries, skipping rows another worker owns.
pub async fn deliver_due(limit: u32) -> laravel::Result<u32> {
    let registry = receivers();
    for _ in 0..limit {
        if !expand(&registry).await? {
            break;
        }
    }
    let mut processed = 0;
    for _ in 0..limit {
        let Some((work, token)) = claim().await? else {
            break;
        };
        let event = Event::find_or_fail(work.event_id).await?;
        let delivery = Delivery {
            idempotency_key: format!("order-event:{}:{}", event.id, work.receiver),
            event,
        };
        let result = match registry.get(&work.receiver) {
            Some(receiver) => receiver.deliver(&delivery).await,
            None => Err(laravel::Error::msg("Receiver is not registered")),
        };
        let row = Pending::query().filter(Pending::id.eq(work.id) & Pending::lease.eq(token));
        match result {
            Ok(()) => {
                update!(row {
                    delivered_at: laravel::now(),
                    lease: None::<String>,
                    last_error: None::<String>
                })
                .await?;
            }
            Err(error) => {
                tracing::warn!(delivery_id=work.id,receiver=%work.receiver,"Order event delivery failed");
                let err = error.to_string().chars().take(500).collect::<String>();
                let seconds = (60_i64 << work.attempts.min(8)).min(3600);
                update!(row {
                    lease: None::<String>,
                    last_error: err,
                    due_at: laravel::now().timestamp() + SignedDuration::from_secs(seconds)
                })
                .await?;
            }
        }
        processed += 1;
    }
    Ok(processed)
}

#[laravel::console::command("order-events:deliver")]
async fn run() -> laravel::Result<()> {
    deliver_due(100).await?;
    Ok(())
}
