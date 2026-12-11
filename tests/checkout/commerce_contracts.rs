use crate::support::product::{create_simple_product, set_product_stock};
use app::models::{
    checkout::Cart,
    product::ProductOrderedInventory,
    sales::{Invoice, Order, OrderTransaction, Shipment},
};
use app::{
    consent,
    sales::{order_creation, outbox},
};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::SignedDuration;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[laravel::test]
async fn withdrawing_a_purpose_preserves_its_versioned_history_and_other_subjects_choices(
    _app: Application,
) -> laravel::Result<()> {
    assert!(consent::current(1, "browser-a", "analytics").await?.is_none());
    let first = consent::record(1, "browser-a", "analytics", "v1", true).await?;
    assert_eq!(
        consent::record(1, "browser-a", "analytics", "v1", true).await?.id,
        first.id
    );
    consent::record(1, "browser-b", "analytics", "v1", true).await?;
    let revoked = consent::record(1, "browser-a", "analytics", "v2", false).await?;
    assert!(!consent::current(1, "browser-a", "analytics").await?.unwrap().granted);
    assert!(consent::current(1, "browser-b", "analytics").await?.unwrap().granted);
    assert!(consent::current(1, "browser-a", "ads").await?.is_none());
    let history = consent::history(1, "browser-a", "analytics").await?;
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].id, revoked.id);
    assert_eq!(history[1].version, "v2");
    Ok(())
}

#[derive(Default)]
struct ExampleReceiver {
    keys: Mutex<Vec<String>>,
}
impl outbox::Receiver for ExampleReceiver {
    fn name(&self) -> &str {
        "test.receiver"
    }
    fn accepts(&self, kind: outbox::Kind) -> bool {
        kind == outbox::Kind::FirstHandover
    }
    fn delay(&self, _: &outbox::Event) -> Duration {
        Duration::from_secs(60)
    }
    fn deliver<'a>(&'a self, d: &'a outbox::Delivery) -> outbox::DeliveryFuture<'a> {
        Box::pin(async move {
            let mut keys = self.keys.lock().unwrap();
            keys.push(d.idempotency_key.clone());
            if keys.len() == 1 {
                return Err(laravel::Error::msg("Temporary receiver failure"));
            }
            assert_eq!(keys[0], keys[1]);
            Ok(())
        })
    }
}
struct ExamplePackage;
impl ServiceProvider for ExamplePackage {
    fn register(&self, app: &mut Registrar) {
        outbox::register(app, Arc::new(ExampleReceiver::default()));
    }
}
fn with_receiver() -> Application {
    app::testing::configure()
        .with_providers(|p| {
            p.add(ExamplePackage);
        })
        .create()
}

#[laravel::test(app=with_receiver)]
async fn real_handover_is_delayed_and_retries_with_the_same_key(app: Application) -> laravel::Result<()> {
    let order = Order::factory().create().await?;
    let shipment = create!(Shipment::factory(){order_id:order.id}).await?;
    let first = laravel::now();
    assert_eq!(
        outbox::Event::query()
            .filter(outbox::Event::order_id.eq(order.id) & outbox::Event::kind.eq("first_handover"))
            .count()
            .await?,
        0
    );
    outbox::first_handover(order.id, shipment.id, first.timestamp()).await?;
    outbox::first_handover(order.id, shipment.id, first.timestamp()).await?;
    assert_eq!(outbox::deliver_due(10).await?, 0);
    app.travel_to(first.clone() + SignedDuration::from_secs(65));
    assert_eq!(outbox::deliver_due(10).await?, 1);
    assert_eq!(outbox::deliver_due(10).await?, 0);
    app.travel_to(first + SignedDuration::from_secs(130));
    assert_eq!(outbox::deliver_due(10).await?, 1);
    assert_eq!(outbox::deliver_due(10).await?, 0);
    Ok(())
}

#[laravel::test]
async fn only_posted_payments_and_real_status_changes_become_events_and_historical_writes_are_silent(
    _app: Application,
) -> laravel::Result<()> {
    let order = Order::factory().create().await?;
    let created = outbox::Event::query()
        .filter(outbox::Event::order_id.eq(order.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(created.event_kind(), Some(outbox::Kind::Created));
    assert_eq!(created.source_key, Some(format!("created:{}", order.id)));
    assert_eq!(created.payload["status"], json!(order.status));
    let invoice = create!(Invoice::factory(){order_id:order.id}).await?;
    update!(Order::query().filter(Order::id.eq(order.id)){status:"processing"}).await?;
    update!(Order::query().filter(Order::id.eq(order.id)){status:"processing"}).await?;
    let tx=create!(OrderTransaction::factory(){order_id:order.id,invoice_id:invoice.id,transaction_id:"contract-012",status:"pending",amount:laravel::numeric::Decimal::from(125)}).await?;
    let events = || outbox::Event::query().filter(outbox::Event::order_id.eq(order.id));
    assert_eq!(events().count().await?, 2);
    for _ in 0..2 {
        update!(OrderTransaction::query().filter(OrderTransaction::id.eq(tx.id)){status:"paid"}).await?;
    }
    assert_eq!(events().count().await?, 3);
    outbox::historical(async || {
        update!(Order::query().filter(Order::id.eq(order.id)){status:"completed"}).await?;
        Ok(())
    })
    .await?;
    assert_eq!(events().count().await?, 3);
    let imported = outbox::historical(async || Ok(Order::factory().create().await?)).await?;
    assert!(
        !outbox::Event::query()
            .filter(outbox::Event::order_id.eq(imported.id))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn repeating_an_order_reuses_its_cart_while_a_second_cart_cannot_reserve_the_last_unit(
    _app: Application,
) -> laravel::Result<()> {
    let p = set_product_stock(
        &create_simple_product(json!({"manage_stock":{"boolean_value":true}})).await?,
        1,
    )
    .await?;
    let first = Cart::factory().create().await?;
    let second = Cart::factory().create().await?;
    let mut payload = json!({"cart_id":first.id,"channel_id":1,"payment":{"method":"cash"},"billing_address":{},
        "items":[{"product_id":p.id,"product_type":"simple","type":"simple","qty_ordered":1,"sku":p.sku}]});
    let order = order_creation::create(&payload).await?;
    assert_eq!(order_creation::create(&payload).await?.id, order.id);
    assert_eq!(
        outbox::Event::query()
            .filter(outbox::Event::order_id.eq(order.id) & outbox::Event::kind.eq("created"))
            .count()
            .await?,
        1
    );
    payload["cart_id"] = json!(second.id);
    let error = order_creation::create(&payload)
        .await
        .expect_err("last unit has already been reserved");
    assert!(
        error
            .downcast_ref::<app::sales::exceptions::InsufficientInventory>()
            .is_some()
    );
    assert_eq!(
        ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(p.id))
            .first()
            .await?
            .unwrap()
            .qty,
        1
    );
    assert!(
        !Order::query()
            .filter(Order::cart_id.eq(second.id as i32))
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test]
async fn external_handover_shares_one_event_with_a_local_shipment_regardless_of_report_order(
    _app: Application,
) -> laravel::Result<()> {
    let at = "2026-01-02T03:04:05Z".parse::<laravel::time::Timestamp>()?;
    let first = Order::factory().create().await?;
    let handovers =
        |id| outbox::Event::query().filter(outbox::Event::order_id.eq(id) & outbox::Event::kind.eq("first_handover"));
    assert_eq!(
        outbox::external_first_handover(first.id, "   ", at)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        422
    );
    assert_eq!(
        outbox::external_first_handover(0, "carrier-ref", at)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        404
    );
    outbox::historical(async || outbox::external_first_handover(first.id, "history", at).await).await?;
    assert_eq!(handovers(first.id).count().await?, 0);
    outbox::external_first_handover(first.id, "carrier-ref", at).await?;
    outbox::external_first_handover(first.id, "carrier-ref", at).await?;
    assert!(
        !Shipment::query()
            .filter(Shipment::order_id.eq(first.id))
            .exists()
            .await?
    );
    let local = create!(Shipment::factory(){order_id:first.id}).await?;
    outbox::first_handover(first.id, local.id, at).await?;
    let [external] = handovers(first.id).get().await?.try_into().expect("one handover");
    assert_eq!(external.payload, json!({"reference":"carrier-ref"}));
    assert_eq!(external.occurred_at, at);

    let second = Order::factory().create().await?;
    let local = create!(Shipment::factory(){order_id:second.id}).await?;
    outbox::first_handover(second.id, local.id, at).await?;
    outbox::external_first_handover(second.id, "carrier-ref", at).await?;
    let [event] = handovers(second.id).get().await?.try_into().expect("one handover");
    assert_eq!(event.payload, json!({"shipment_id":local.id}));
    Ok(())
}

#[laravel::test]
async fn external_facts_are_scoped_by_order_topic_and_reference_and_reject_conflicting_replays(
    _app: Application,
) -> laravel::Result<()> {
    let at = "2026-01-02T03:04:05Z".parse::<laravel::time::Timestamp>()?;
    let order = Order::factory().create().await?;
    let events =
        || outbox::Event::query().filter(outbox::Event::order_id.eq(order.id) & outbox::Event::kind.eq("external"));
    let facts = json!({"amount":100,"currency":"EUR"});
    outbox::historical(async || outbox::external(order.id, "refund", "1", facts.clone(), at).await).await?;
    assert_eq!(events().count().await?, 0);
    for (topic, reference) in [("", "1"), ("refund", " ")] {
        assert_eq!(
            outbox::external(order.id, topic, reference, facts.clone(), at)
                .await
                .unwrap_err()
                .status()
                .as_u16(),
            422
        );
    }
    assert_eq!(
        outbox::external(0, "refund", "1", facts.clone(), at)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        404
    );
    outbox::external(order.id, "refund", "1", facts.clone(), at).await?;
    outbox::external(
        order.id,
        "refund",
        "1",
        json!({"currency":"EUR","amount":100.0}),
        at + SignedDuration::from_secs(10),
    )
    .await?;
    assert_eq!(
        outbox::external(order.id, "refund", "1", json!({"amount":99}), at)
            .await
            .unwrap_err()
            .status()
            .as_u16(),
        409
    );
    let [event] = events().get().await?.try_into().expect("one external fact");
    assert_eq!(event.event_kind(), Some(outbox::Kind::External));
    assert_eq!(event.payload, json!({"topic":"refund","reference":"1","facts":facts}));
    assert_eq!(event.occurred_at, at);
    outbox::external(order.id, "document", "1", json!({}), at).await?;
    outbox::external(order.id, "refund", "2", json!({}), at).await?;
    let other = Order::factory().create().await?;
    outbox::external(other.id, "refund", "1", json!({}), at).await?;
    assert_eq!(events().count().await?, 3);
    assert_eq!(
        outbox::Event::query()
            .filter(outbox::Event::order_id.eq(other.id) & outbox::Event::kind.eq("external"))
            .count()
            .await?,
        1
    );
    Ok(())
}
