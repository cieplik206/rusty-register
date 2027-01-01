//! Levels an external stock system reports in batches.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use app::inventory::levels::{Level, Outcome, Refusal, Report, report};
use app::models::product::{Product, ProductInventoryIndex, ProductOrderedInventory};
use laravel::{db, model::create, testing::prelude::*, time::SignedDuration};

use crate::support::product::{create_simple_product, default_channel};

async fn product(sku: &str) -> laravel::Result<Product> {
    create!(Product::factory() { sku: sku, r#type: "simple" }).await
}

async fn source() -> laravel::Result<u32> {
    Ok(db::query!("SELECT id FROM inventory_sources WHERE code='default'")
        .scalar::<u32>()
        .await?
        .unwrap())
}

fn level(sku: &str, qty: i32, version: Option<i64>) -> Level {
    Level {
        sku: sku.into(),
        qty,
        version,
        item_revision: None,
        availability_revision: None,
    }
}

/// Reports as if sent the given number of seconds from now.
async fn send(after: i64, levels: &[Level]) -> laravel::Result<Vec<Outcome>> {
    let from = Report {
        system: "pms",
        reference: "test",
        inventory_source: source().await?,
        channel: None,
        sent_at: laravel::now().timestamp() + SignedDuration::from_secs(after),
    };
    report(&from, levels).await
}

async fn stock(product: &Product) -> laravel::Result<(i32, i32)> {
    let id = product.id;
    let qty = db::query!("SELECT qty FROM product_inventories WHERE product_id={id}")
        .scalar::<i32>()
        .await?
        .unwrap();
    let index = ProductInventoryIndex::query()
        .filter(ProductInventoryIndex::product_id.eq(id))
        .filter(ProductInventoryIndex::channel_id.eq(default_channel().await?.id))
        .first_or_fail()
        .await?;
    Ok((qty, index.qty))
}

/// Something other than the stock system changes the physical quantity, as a shipment does.
async fn ship(product: &Product, units: i32) -> laravel::Result<()> {
    let id = product.id;
    db::query!("UPDATE product_inventories SET qty=qty-{units} WHERE product_id={id}")
        .statement()
        .await?;
    Ok(())
}

#[laravel::test]
async fn versions_order_the_levels_whatever_the_clock_says(_app: Application) -> laravel::Result<()> {
    let p = product("V").await?;
    let first = send(10, &[level("V", 7, Some(2))]).await?;
    assert!(first[0].changed);
    assert_eq!(first[0].item.unwrap().qty, 7);

    let older = send(20, &[level("V", 10, Some(1))]).await?;
    assert_eq!((older[0].refusal, older[0].changed), (Some(Refusal::Stale), false));
    assert_eq!(older[0].item.unwrap().qty, 7);
    let conflict = send(20, &[level("V", 6, Some(2))]).await?;
    assert_eq!(conflict[0].refusal, Some(Refusal::VersionConflict));
    let unversioned = send(20, &[level("V", 6, None)]).await?;
    assert_eq!(unversioned[0].refusal, Some(Refusal::VersionRequired));
    assert_eq!(stock(&p).await?, (7, 7));

    // A clock behind the shop's does not matter while nobody else moved the stock.
    let newer = send(-120, &[level("V", 3, Some(3))]).await?;
    assert!(newer[0].changed);
    assert_eq!(stock(&p).await?, (3, 3));
    Ok(())
}

#[laravel::test]
async fn without_versions_the_time_of_sending_orders_the_levels(_app: Application) -> laravel::Result<()> {
    let p = product("T").await?;
    assert!(send(0, &[level("T", 3, None)]).await?[0].changed);
    assert_eq!(
        send(-30, &[level("T", 10, None)]).await?[0].refusal,
        Some(Refusal::Stale)
    );
    let again = send(0, &[level("T", 3, None)]).await?;
    assert_eq!((again[0].refusal, again[0].changed), (None, false));
    assert_eq!(stock(&p).await?, (3, 3));
    Ok(())
}

#[laravel::test]
async fn a_level_from_before_a_shipment_does_not_bring_the_units_back(app: Application) -> laravel::Result<()> {
    let p = product("S").await?;
    send(0, &[level("S", 5, Some(1))]).await?;
    app.travel_to(laravel::now() + SignedDuration::from_secs(60));
    db::query!("ALTER TABLE rr_api_movements ALTER COLUMN created_at SET DEFAULT now()+interval '60 seconds'")
        .statement()
        .await?;
    ship(&p, 2).await?;

    let late = send(-30, &[level("S", 5, Some(2))]).await?;
    assert_eq!(late[0].refusal, Some(Refusal::Stale));
    let replay = send(30, &[level("S", 5, Some(1))]).await?;
    assert_eq!(replay[0].refusal, Some(Refusal::Stale));
    assert_eq!(stock(&p).await?.0, 3);

    let revision = replay[0].item.unwrap().revision;
    let mut exact = level("S", 3, Some(3));
    exact.item_revision = Some(revision - 1);
    assert_eq!(
        send(-30, &[exact.clone()]).await?[0].refusal,
        Some(Refusal::ItemChanged)
    );
    exact.item_revision = Some(revision);
    assert_eq!(send(-30, &[exact]).await?[0].refusal, None);
    Ok(())
}

#[laravel::test]
async fn reservations_stay_and_lower_only_what_can_be_sold(_app: Application) -> laravel::Result<()> {
    let p = product("R").await?;
    create!(ProductOrderedInventory {
        product_id: p.id,
        channel_id: default_channel().await?.id,
        qty: 4
    })
    .await?;
    send(0, &[level("R", 10, Some(1))]).await?;
    assert_eq!(stock(&p).await?, (10, 6));
    for version in [2, 3] {
        send(0, &[level("R", 9, Some(version))]).await?;
        assert_eq!(stock(&p).await?, (9, 5));
    }
    Ok(())
}

#[laravel::test]
async fn one_bad_item_does_not_stop_the_others(_app: Application) -> laravel::Result<()> {
    let p = create_simple_product(serde_json::json!({})).await?;
    create!(Product::factory() { sku: "PARENT", r#type: "configurable" }).await?;
    let levels = [
        level(&p.sku, 4, None),
        level("NOBODY", 1, None),
        level("PARENT", 1, None),
    ];
    let outcomes = send(0, &levels).await?;
    let refusals: Vec<_> = outcomes.iter().map(|o| o.refusal).collect();
    assert_eq!(refusals, [None, Some(Refusal::UnknownSku), Some(Refusal::NotStocked)]);
    assert_eq!(stock(&p).await?.0, 4);
    Ok(())
}

#[laravel::test]
async fn the_number_of_queries_does_not_grow_with_the_batch(_app: Application) -> laravel::Result<()> {
    let mut levels = Vec::new();
    for n in 0..60 {
        let sku = format!("Q-{n}");
        product(&sku).await?;
        levels.push(level(&sku, 5, Some(1)));
    }
    send(0, &levels[..1]).await?;
    let queries = Arc::new(AtomicUsize::new(0));
    let counter = queries.clone();
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::Relaxed);
    });
    send(0, &levels[1..3]).await?;
    let two = queries.swap(0, Ordering::Relaxed);
    let outcomes = send(0, &levels[3..]).await?;
    assert!(outcomes.iter().all(|o| o.changed));
    assert_eq!(queries.load(Ordering::Relaxed), two);
    Ok(())
}

#[laravel::test]
async fn a_reservation_outdates_a_level_computed_before_it_although_no_unit_moved(
    _app: Application,
) -> laravel::Result<()> {
    let p = product("A").await?;
    let channel = default_channel().await?.id;
    let from = Report {
        system: "pms",
        reference: "test",
        inventory_source: source().await?,
        channel: Some(channel),
        sent_at: laravel::now().timestamp(),
    };
    let computed = |qty, version, item_revision, availability_revision| Level {
        item_revision,
        availability_revision,
        ..level("A", qty, Some(version))
    };
    let first = report(&from, &[computed(5, 1, None, None)]).await?;
    let known = first[0].item.unwrap();
    let pool = known.availability_revision.unwrap();

    let id = p.id;
    db::query!("INSERT INTO product_ordered_inventories(product_id,channel_id,qty) VALUES({id},{channel},2)")
        .statement()
        .await?;
    let late = report(&from, &[computed(4, 2, Some(known.revision), Some(pool))]).await?;
    assert_eq!(late[0].refusal, Some(Refusal::AvailabilityChanged));
    assert_eq!(late[0].refusal.unwrap().code(), "availability_changed");
    let now = late[0].item.unwrap();
    assert_eq!((now.qty, now.revision), (5, known.revision));
    assert!(now.availability_revision.unwrap() > pool);
    assert_eq!(stock(&p).await?.0, 5);

    // A refused version was not taken, so it goes through with the revisions of now.
    let again = report(&from, &[computed(4, 2, Some(now.revision), now.availability_revision)]).await?;
    assert!(again[0].refusal.is_none() && again[0].changed);
    assert_eq!(stock(&p).await?.0, 4);

    // A moved unit is the item's own change, as for a client that knows nothing else.
    let item = again[0].item.unwrap();
    ship(&p, 1).await?;
    let moved = report(
        &from,
        &[computed(4, 3, Some(item.revision), item.availability_revision)],
    )
    .await?;
    assert_eq!(moved[0].refusal, Some(Refusal::ItemChanged));
    Ok(())
}
