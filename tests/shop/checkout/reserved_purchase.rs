//! Purchases of a shop whose stock belongs to another system.

use app::events::OrderSaving;
use app::models::product::{Product, ProductOrderedInventory};
use app::models::sales::{Invoice, Order, OrderItem, OrderTransaction};
use app::payment::gateways::Exposure;
use app::sales::orders;
use app::sales::reservations::{self, Part, Payment, Status};
use laravel::event::Event;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::SignedDuration;
use laravel::{db, mail};
use serde_json::json;

use crate::support::authority::{Fault, Warehouse, app as with_warehouse};
use crate::support::order::ship_order;
use crate::support::payments::{CASH_ON_DELIVERY, ONLINE};
use crate::support::product::{
    create_bundle_product, create_configurable_product, create_simple_product, set_product_stock,
};
use crate::support::shop::Shopper;

async fn product(stock: i32) -> laravel::Result<Product> {
    let product = create_simple_product(json!({
        "manage_stock": {"boolean_value": true}, "price": {"float_value": 10.0},
    }))
    .await?;
    set_product_stock(&product, stock).await
}

async fn ready(shopper: &Shopper, product: &Product, qty: i32) -> laravel::Result<u32> {
    shopper
        .prepare_cart_for_checkout(product.clone(), json!({}), "free_free", Some(ONLINE), qty)
        .await
}

async fn bought(shopper: &Shopper, product: &Product, qty: i32) -> laravel::Result<Order> {
    let cart = ready(shopper, product, qty).await?;
    let response = shopper.confirm(json!({})).await;
    response.assert_ok();
    assert!(
        response.json()["data"]["redirect_url"]
            .as_str()
            .unwrap()
            .starts_with("https://gateway.test/"),
        "{}",
        response.text()
    );
    of_cart(cart).await
}

async fn of_cart(cart: u32) -> laravel::Result<Order> {
    Order::query()
        .filter(Order::cart_id.eq(cart as i32))
        .first_or_fail()
        .await
}

fn refused(response: &TestResponse, reason: &str) {
    response.assert_status(409).assert_json_path("reason", reason);
    assert!(response.json().get("cart").is_none());
}

async fn reserved(product_id: u32) -> laravel::Result<i32> {
    Ok(ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product_id))
        .value(ProductOrderedInventory::qty)
        .await?
        .unwrap_or_default())
}

async fn posts(order: &Order, amount: Decimal, kind: &str) -> laravel::Result<()> {
    let invoice = create!(Invoice::factory() { order_id: order.id }).await?;
    create!(OrderTransaction::factory() {
        order_id: order.id, invoice_id: invoice.id, amount: amount, r#type: kind, payment_method: ONLINE,
        status: if kind == "refund" { "refunded" } else { "paid" },
    })
    .await?;
    Ok(())
}

async fn pays(order: &Order) -> laravel::Result<()> {
    posts(order, order.base_grand_total.clone().unwrap(), "payment").await
}

/// The reservation's state, review and the code this shop blocks the warehouse with.
async fn standing(order: &Order) -> laravel::Result<(String, Option<String>, Option<&'static str>)> {
    let id = order.id;
    let row = db::query!("SELECT state,review FROM purchase_reservations WHERE order_id={id}")
        .select_one()
        .await?
        .unwrap();
    let blocked = reservations::blocks_fulfillment(id).await?;
    Ok((row.try_get("state")?, row.try_get("review")?, blocked))
}

fn later(app: &Application, seconds: i64) {
    app.travel_to(laravel::now() + SignedDuration::from_secs(seconds));
}

#[laravel::test(app = with_warehouse)]
async fn an_order_is_created_from_exactly_what_was_granted_and_goes_on_once_its_payment_is_confirmed(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(5).await?;
    let order = bought(&Shopper::new(&app), &product, 2).await?;

    let hold = warehouse.hold(0);
    assert_eq!(warehouse.calls(), [format!("reserve {}", hold.purchase.cart)]);
    assert_eq!(
        serde_json::to_value(&hold.purchase.lines)?,
        json!([{"id": "L1", "sku": product.sku, "variant_id": format!("var_{}", product.id), "qty": 2}])
    );
    assert_eq!(reserved(product.id).await?, 2);
    assert_eq!(
        standing(&order).await?,
        ("held".into(), None, Some("reservation_unconfirmed"))
    );
    assert!(ship_order(&order, vec![], None).await.is_err());
    assert_eq!(reservations::authorize_payment(order.id).await?, Payment::Allowed);

    pays(&order).await?;
    assert_eq!(reservations::reconcile_due(10).await?, 1);
    assert_eq!(warehouse.hold(0).receipt.status, Status::Confirmed);
    assert_eq!(warehouse.hold(0).receipt.order_id, Some(format!("ord_{}", order.id)));
    assert_eq!(standing(&order).await?, ("confirmed".into(), None, None));
    assert_eq!(reservations::authorize_payment(order.id).await?, Payment::Settled);

    // Nothing is due, so nothing is said again.
    let said = warehouse.calls().len();
    assert_eq!(reservations::reconcile_due(10).await?, 0);
    assert_eq!(warehouse.calls().len(), said);
    ship_order(&order, vec![], None).await?;
    assert_eq!(reserved(product.id).await?, 0);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_channel_the_authority_does_not_cover_sells_as_before(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    warehouse.state().covers = false;
    let product = product(5).await?;
    let order = bought(&Shopper::new(&app), &product, 1).await?;
    assert!(warehouse.calls().is_empty());
    assert_eq!(reservations::authorize_payment(order.id).await?, Payment::Allowed);
    assert_eq!(reservations::blocks_fulfillment(order.id).await?, None);
    ship_order(&order, vec![], None).await?;

    // Once the channel is covered, an older order is not paid without a reservation.
    warehouse.state().covers = true;
    assert_eq!(
        reservations::authorize_payment(order.id).await?,
        Payment::Blocked("reservation_missing")
    );
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn without_an_answer_there_is_no_order_and_the_next_try_repeats_the_same_purchase(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    let product = product(5).await?;
    let cart = ready(&shopper, &product, 1).await?;
    warehouse.fails([Fault::Down, Fault::Down, Fault::Down]);
    refused(&shopper.confirm(json!({})).await, "reservation_unavailable");
    assert!(!Order::query().filter(Order::cart_id.eq(cart as i32)).exists().await?);
    assert_eq!(reserved(product.id).await?, 0);

    shopper.confirm(json!({})).await.assert_ok();
    let calls = warehouse.calls();
    assert_eq!(calls.len(), 4);
    assert!(calls.iter().all(|call| *call == calls[0]), "{calls:?}");
    assert_eq!(warehouse.state().holds.len(), 1);
    of_cart(cart).await?;
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_lost_answer_is_found_by_repeating_the_purchase(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    warehouse.fails([Fault::Lost]);
    bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    assert_eq!(warehouse.calls().len(), 2);
    assert_eq!(warehouse.state().holds.len(), 1);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_refusal_after_a_lost_answer_does_not_hide_what_the_lost_one_took(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    ready(&shopper, &product(5).await?, 1).await?;
    warehouse.fails([Fault::Lost, Fault::Refuses("insufficient_stock")]);
    shopper.confirm(json!({})).await.assert_ok();
    assert_eq!(warehouse.calls().last().unwrap(), "find_by_cart");
    assert_eq!(warehouse.state().holds.len(), 1);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn what_the_authority_refuses_is_not_sold(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(5).await?;
    warehouse.state().stock.insert(format!("var_{}", product.id), 1);
    let shopper = Shopper::new(&app);
    let cart = ready(&shopper, &product, 2).await?;
    refused(&shopper.confirm(json!({})).await, "out_of_stock");
    assert!(!Order::query().filter(Order::cart_id.eq(cart as i32)).exists().await?);

    // A definite refusal closes the try, so the customer may buy less.
    warehouse.state().stock.clear();
    shopper.confirm(json!({})).await.assert_ok();
    let calls = warehouse.calls();
    assert_eq!(calls.len(), 2);
    assert_ne!(calls[0], calls[1]);
    Ok(())
}

fn with_broken_orders() -> Application {
    use crate::support::authority::WarehousePackage;
    use crate::support::payments::{OnlineTestPackage, TestPaymentsServiceProvider};
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(TestPaymentsServiceProvider);
            providers.add(OnlineTestPackage);
            providers.add(WarehousePackage);
        })
        .with_events(|events, _| {
            events.listen_at_dispatch(async |_: Event<OrderSaving>| Err(laravel::Error::msg("injected order failure")));
        })
        .create()
}

#[laravel::test(app = with_broken_orders)]
async fn stock_granted_to_an_order_that_could_not_be_created_is_given_back(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    let cart = ready(&shopper, &product(5).await?, 1).await?;
    shopper.confirm(json!({})).await.assert_status(500);
    assert!(!Order::query().filter(Order::cart_id.eq(cart as i32)).exists().await?);
    assert_eq!(warehouse.hold(0).receipt.status, Status::Held);

    // The first notice gets lost, and the same one is repeated after a restart.
    warehouse.fails([Fault::Lost]);
    reservations::reconcile_due(10).await?;
    later(&app, 90);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Released);
    assert_eq!(warehouse.hold(0).receipt.version, 2);
    let calls = warehouse.calls();
    assert!(calls[1].starts_with("cancel ") && calls[1] == calls[2], "{calls:?}");
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn another_offer_waits_until_the_earlier_try_is_settled(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    let product = product(5).await?;
    ready(&shopper, &product, 1).await?;
    warehouse.fails([Fault::Lost, Fault::Down, Fault::Down]);
    refused(&shopper.confirm(json!({})).await, "reservation_unavailable");

    // The cart grows to three, and the warehouse is still silent about the first try.
    ready(&shopper, &product, 2).await?;
    warehouse.fails([Fault::Down]);
    refused(&shopper.confirm(json!({})).await, "reservation_settling");
    assert_eq!(warehouse.state().holds.len(), 1);

    shopper.confirm(json!({})).await.assert_ok();
    let statuses: Vec<_> = (0..2).map(|i| warehouse.hold(i).receipt.status).collect();
    assert_eq!(statuses, [Status::Released, Status::Held]);
    assert_eq!(warehouse.hold(1).purchase.lines[0].qty, 3);
    assert_ne!(warehouse.hold(0).purchase.cart, warehouse.hold(1).purchase.cart);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_purchase_settled_later_than_any_term_is_refused_before_anybody_is_asked(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let shopper = Shopper::new(&app);
    shopper
        .prepare_cart_for_checkout(product(5).await?, json!({}), "free_free", Some(CASH_ON_DELIVERY), 1)
        .await?;
    refused(&shopper.confirm(json!({})).await, "reservation_payment_method");
    assert!(Warehouse::current().calls().is_empty());
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn payment_is_allowed_only_while_the_authority_says_the_stock_is_held(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    let asks = async || reservations::authorize_payment(order.id).await;

    warehouse.fails([Fault::Down, Fault::Down, Fault::Down]);
    assert_eq!(asks().await?, Payment::Blocked("authority_unavailable"));
    warehouse.fails([Fault::Down]);
    assert_eq!(asks().await?, Payment::Allowed);

    let id = order.id;
    db::query!("UPDATE order_items SET qty_reserved=0 WHERE order_id={id}")
        .statement()
        .await?;
    assert_eq!(asks().await?, Payment::Blocked("local_reservation_differs"));
    db::query!("UPDATE order_items SET qty_reserved=1 WHERE order_id={id}")
        .statement()
        .await?;

    later(&app, 901);
    assert_eq!(asks().await?, Payment::Blocked("reservation_expired"));
    {
        let mut state = warehouse.state();
        state.holds[0].receipt.status = Status::Released;
        state.holds[0].receipt.version = 2;
    }
    assert_eq!(asks().await?, Payment::Blocked("reservation_not_held"));
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn stock_is_given_up_only_once_no_money_can_arrive(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(5).await?;
    let order = bought(&Shopper::new(&app), &product, 1).await?;
    warehouse.state().exposure = Exposure::Open;
    // A little after the term, as the two clocks may differ.
    later(&app, 901);
    reservations::reconcile_due(10).await?;
    assert_eq!(reservations::overdue().await?[0].last_error, None);
    later(&app, 30);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.version, 1);
    assert_eq!(
        reservations::overdue().await?[0].last_error.as_deref(),
        Some("payment_outcome_unknown")
    );

    warehouse.state().exposure = Exposure::Closed;
    later(&app, 61);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Expired);
    assert_eq!(
        standing(&order).await?,
        ("expired".into(), None, Some("reservation_unconfirmed"))
    );
    assert_eq!(reserved(product.id).await?, 0);
    assert_eq!(Order::find_or_fail(order.id).await?.status, order.status);
    assert!(reservations::overdue().await?.is_empty());

    // Money that comes after all is kept, and nothing else happens by itself.
    pays(&order).await?;
    reservations::reconcile_due(10).await?;
    assert_eq!(
        standing(&order).await?,
        (
            "expired".into(),
            Some("payment_after_expiry".into()),
            Some("reservation_review")
        )
    );
    assert_eq!(reserved(product.id).await?, 0);
    assert!(ship_order(&order, vec![], None).await.is_err());
    assert_eq!(
        reservations::overdue().await?[0].review.as_deref(),
        Some("payment_after_expiry")
    );
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_payment_just_allowed_counts_as_open_until_its_package_has_recorded_it(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    later(&app, 850);
    assert_eq!(reservations::authorize_payment(order.id).await?, Payment::Allowed);
    later(&app, 60);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Held);
    // A declined code says nothing about the one typed in a moment ago.
    warehouse.state().exposure = Exposure::Closed;
    later(&app, 61);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Held);
    assert!(reservations::was_payable(order.id).await?);
    later(&app, 240);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Expired);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_confirmation_survives_lost_answers_and_changes_behind_its_back(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    pays(&order).await?;
    warehouse.fails([Fault::Lost]);
    reservations::reconcile_due(10).await?;
    assert_eq!(standing(&order).await?.0, "held");
    later(&app, 90);
    reservations::reconcile_due(10).await?;
    let confirms: Vec<_> = warehouse
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("confirm"))
        .collect();
    assert!(confirms.len() == 2 && confirms[0] == confirms[1], "{confirms:?}");
    assert_eq!(standing(&order).await?, ("confirmed".into(), None, None));
    assert_eq!(warehouse.hold(0).receipt.version, 2);

    // The warehouse moved on by itself, and the shop follows without touching a newer version.
    warehouse.state().holds[0].receipt.version = 4;
    later(&app, 16 * 60);
    reservations::reconcile_due(10).await?;
    let id = order.id;
    let version = db::query!("SELECT version FROM purchase_reservations WHERE order_id={id}").scalar::<i64>();
    assert_eq!(version.await?, Some(4));
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_notice_about_an_older_version_is_decided_again(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    warehouse.state().holds[0].receipt.version = 2;
    pays(&order).await?;
    reservations::reconcile_due(10).await?;
    let calls = warehouse.calls();
    let confirms: Vec<_> = calls.iter().filter(|call| call.starts_with("confirm")).collect();
    assert!(confirms.len() == 2 && confirms[0] != confirms[1], "{calls:?}");
    assert_eq!(standing(&order).await?, ("confirmed".into(), None, None));
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn only_exactly_the_amount_due_confirms_a_purchase(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(9).await?;
    for (amounts, review) in [
        (vec![("payment", 9)], Some("payment_mismatch")),
        (vec![("payment", 11)], Some("payment_mismatch")),
        (vec![("payment", 10), ("refund", 3)], Some("payment_mismatch")),
        (vec![("payment", 6), ("payment", 4)], None),
    ] {
        let order = bought(&Shopper::new(&app), &product, 1).await?;
        for (kind, amount) in &amounts {
            posts(&order, Decimal::from(*amount), kind).await?;
        }
        let confirmed = || {
            warehouse
                .calls()
                .iter()
                .filter(|call| call.starts_with("confirm"))
                .count()
        };
        let before = confirmed();
        reservations::reconcile_due(10).await?;
        assert_eq!(standing(&order).await?.1.as_deref(), review, "{amounts:?}");
        assert_eq!(confirmed() - before, usize::from(review.is_none()), "{amounts:?}");
    }
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_late_confirmation_keeps_the_money_and_waits_for_a_person(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    later(&app, 901);
    pays(&order).await?;
    for _ in 0..3 {
        reservations::reconcile_due(10).await?;
        later(&app, 3600);
    }
    let confirms = warehouse
        .calls()
        .iter()
        .filter(|call| call.starts_with("confirm"))
        .count();
    assert_eq!(confirms, 1);
    assert_eq!(warehouse.hold(0).receipt.status, Status::Held);
    assert_eq!(
        standing(&order).await?,
        (
            "held".into(),
            Some("payment_after_expiry".into()),
            Some("reservation_review")
        )
    );
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_cancelled_order_gives_its_stock_back_unless_it_is_paid(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(9).await?;
    let unpaid = bought(&Shopper::new(&app), &product, 1).await?;
    warehouse.state().exposure = Exposure::Open;
    assert!(orders::cancel(&unpaid).await?);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Held);
    warehouse.state().exposure = Exposure::Rejected;
    later(&app, 61);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(0).receipt.status, Status::Released);
    assert!(warehouse.calls().last().unwrap().starts_with("reject "));

    let late = bought(&Shopper::new(&app), &product, 1).await?;
    assert!(orders::cancel(&late).await?);
    pays(&late).await?;
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(1).receipt.status, Status::Held);
    assert_eq!(standing(&late).await?.1.as_deref(), Some("paid_after_cancellation"));

    // Once the money went back, so does the stock.
    warehouse.state().exposure = Exposure::Paid;
    posts(&late, late.base_grand_total.clone().unwrap(), "refund").await?;
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(1).receipt.status, Status::Released);
    assert_eq!(standing(&late).await?.1, None);

    // A package that kept the money of a cancelled order apart is the only one to know about it.
    let apart = bought(&Shopper::new(&app), &product, 1).await?;
    assert!(orders::cancel(&apart).await?);
    reservations::reconcile_due(10).await?;
    assert_eq!(warehouse.hold(2).receipt.status, Status::Held);
    assert_eq!(standing(&apart).await?.1.as_deref(), Some("paid_after_cancellation"));

    // Somebody refunds it and frees the stock at the warehouse, and the shop takes that over.
    {
        let mut state = warehouse.state();
        state.holds[2].receipt.status = Status::Released;
        state.holds[2].receipt.version = 2;
    }
    reservations::reconcile(apart.id).await?;
    assert_eq!(standing(&apart).await?.0, "released");
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_set_sold_as_one_product_takes_its_parts(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let (set, x, y) = (product(5).await?, product(6).await?, product(5).await?);
    let part = |product: &Product, qty| Part {
        product_id: product.id,
        qty,
    };
    warehouse.state().sets.insert(set.id, vec![part(&x, 2), part(&y, 1)]);
    let shopper = Shopper::new(&app);
    let order = bought(&shopper, &set, 2).await?;

    let line = &warehouse.hold(0).purchase.lines[0];
    assert_eq!((line.sku.as_str(), line.qty), (set.sku.as_str(), 2));
    let parts: Vec<_> = line
        .components
        .iter()
        .map(|part| (part.sku.clone(), part.qty))
        .collect();
    assert_eq!(parts, [(x.sku.clone(), 2), (y.sku.clone(), 1)]);
    assert_eq!(
        (reserved(set.id).await?, reserved(x.id).await?, reserved(y.id).await?),
        (0, 4, 2)
    );
    let sold = order.items().first_or_fail().await?;
    assert_eq!((sold.product_id, sold.qty_ordered), (Some(set.id), Some(2)));
    assert_eq!(sold.total, Decimal::from(20));

    // Two sets need four units of a part of which two are left.
    let second = Shopper::new(&app);
    ready(&second, &set, 2).await?;
    refused(&second.confirm(json!({})).await, "out_of_stock");
    assert_eq!(reserved(y.id).await?, 2);

    pays(&order).await?;
    reservations::reconcile_due(10).await?;
    ship_order(&order, vec![(sold.id, 1)], None).await?;
    assert_eq!((reserved(x.id).await?, reserved(y.id).await?), (2, 1));
    ship_order(&order, vec![], None).await?;
    assert_eq!((reserved(x.id).await?, reserved(y.id).await?), (0, 0));
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_held_set_stays_off_sale_although_its_parts_are_not(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let (set, part) = (product(5).await?, product(5).await?);
    warehouse.state().sets.insert(
        set.id,
        vec![Part {
            product_id: part.id,
            qty: 1,
        }],
    );
    let shopper = Shopper::new(&app);
    let cart = ready(&shopper, &set, 1).await?;
    app::inventory::holds::set(set.id, "test", &["composition".into()]).await?;
    shopper.confirm(json!({})).await;
    assert!(!Order::query().filter(Order::cart_id.eq(cart as i32)).exists().await?);
    reservations::reconcile_due(10).await?;
    assert!(
        warehouse
            .state()
            .holds
            .iter()
            .all(|hold| hold.receipt.status == Status::Released)
    );
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn variants_and_native_bundles_are_reserved_by_what_leaves_the_warehouse(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let configurable = create_configurable_product(&[10.0, 20.0]).await?;
    bought(&Shopper::new(&app), &configurable, 2).await?;
    let line = warehouse.hold(0).purchase.lines[0].clone();
    assert_ne!(line.variant_id, format!("var_{}", configurable.id));
    assert!(line.components.is_empty() && line.qty == 2);

    let bundle = create_bundle_product(&[10.0, 20.0]).await?;
    let order = bought(&Shopper::new(&app), &bundle, 2).await?;
    let line = warehouse.hold(1).purchase.lines[0].clone();
    assert_eq!(line.variant_id, format!("var_{}", bundle.id));
    assert!(!line.components.is_empty());
    for part in &line.components {
        let id: u32 = part.variant_id.trim_start_matches("var_").parse()?;
        let item = OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .filter(OrderItem::product_id.eq(id))
            .first_or_fail()
            .await?;
        assert_eq!(item.qty_reserved, Some((part.qty * line.qty) as i32));
    }
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn an_answer_about_another_purchase_proves_nothing(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    warehouse.state().holds[0].receipt.cart = "another".into();
    assert_eq!(
        reservations::authorize_payment(order.id).await?,
        Payment::Blocked("reservation_review")
    );
    reservations::reconcile(order.id).await?;
    assert_eq!(standing(&order).await?.1.as_deref(), Some("answer_mismatch"));
    let cart = db::query!("SELECT reference FROM purchase_reservations")
        .scalar::<String>()
        .await?
        .unwrap();
    warehouse.state().holds[0].receipt.cart = cart.clone();
    reservations::reconcile_cart(&cart).await?;
    assert_eq!(reservations::authorize_payment(order.id).await?, Payment::Allowed);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_refusal_settles_nothing_while_another_request_may_still_be_carried_out(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    ready(&shopper, &product(5).await?, 1).await?;
    let short = || Fault::Refuses("insufficient_stock");
    let none = || Fault::Refuses("hold_not_found");
    warehouse.fails([Fault::Down, short(), none(), short(), none()]);
    refused(&shopper.confirm(json!({})).await, "reservation_unavailable");
    let asked = warehouse.calls()[0].clone();
    later(&app, 121);
    warehouse.fails([short(), none()]);
    reservations::reconcile_due(10).await?;
    let state = async || {
        db::query!("SELECT state FROM purchase_reservations")
            .scalar::<String>()
            .await
    };
    assert_eq!(state().await?.as_deref(), Some("requested"));

    // Nothing can be granted after the term, so now the refusal is the answer.
    later(&app, 901);
    warehouse.fails([short(), none()]);
    reservations::reconcile_due(10).await?;
    assert_eq!(state().await?.as_deref(), Some("refused"));
    assert!(
        warehouse
            .calls()
            .iter()
            .all(|call| *call == asked || call == "find_by_cart")
    );
    shopper.confirm(json!({})).await.assert_ok();
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn other_content_under_the_same_name_is_never_taken_for_a_reservation(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let shopper = Shopper::new(&app);
    let cart = ready(&shopper, &product(5).await?, 1).await?;
    let conflict = || Fault::Refuses("cart_conflict");
    warehouse.fails([Fault::Lost, conflict(), conflict()]);
    refused(&shopper.confirm(json!({})).await, "reservation_unavailable");
    assert!(!Order::query().filter(Order::cart_id.eq(cart as i32)).exists().await?);
    assert!(!warehouse.calls().contains(&"find_by_cart".to_owned()));
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn one_purchase_without_an_answer_does_not_keep_the_others_waiting(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(9).await?;
    let stuck = Shopper::new(&app);
    ready(&stuck, &product, 1).await?;
    warehouse.fails([Fault::Down, Fault::Down, Fault::Down]);
    refused(&stuck.confirm(json!({})).await, "reservation_unavailable");
    let order = bought(&Shopper::new(&app), &product, 1).await?;
    later(&app, 121);
    pays(&order).await?;

    warehouse.state().silent = true;
    let asked = warehouse.calls().len();
    assert_eq!(reservations::reconcile_due(50).await?, 2);
    assert_eq!(warehouse.calls().len() - asked, 2);
    assert_eq!(standing(&order).await?.0, "confirmed");
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn what_a_person_decides_at_the_authority_ends_an_open_payment(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(5).await?;
    let order = bought(&Shopper::new(&app), &product, 1).await?;
    warehouse.state().exposure = Exposure::Open;
    later(&app, 931);
    reservations::reconcile_due(10).await?;
    assert_eq!(standing(&order).await?.0, "held");
    {
        let mut state = warehouse.state();
        state.holds[0].receipt.status = Status::Released;
        state.holds[0].receipt.version = 2;
    }
    reservations::reconcile(order.id).await?;
    assert_eq!(standing(&order).await?.0, "released");
    assert_eq!(reserved(product.id).await?, 0);
    assert!(reservations::overdue().await?.is_empty());
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_refused_change_is_sent_again_only_when_somebody_asks(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let order = bought(&Shopper::new(&app), &product(5).await?, 1).await?;
    later(&app, 931);
    warehouse.state().frozen = true;
    for _ in 0..3 {
        reservations::reconcile_due(10).await?;
        later(&app, 3600);
    }
    assert_eq!(standing(&order).await?.1.as_deref(), Some("invalid_hold_transition"));
    let sent = || {
        let calls = warehouse.calls();
        calls.iter().filter(|call| call.starts_with("expire ")).count()
    };
    assert_eq!(sent(), 1);
    reservations::reconcile(order.id).await?;
    assert_eq!(sent(), 2);
    assert_eq!(standing(&order).await?.1.as_deref(), Some("invalid_hold_transition"));
    warehouse.state().frozen = false;
    reservations::reconcile(order.id).await?;
    assert_eq!(sent(), 3);
    assert_eq!(warehouse.hold(0).receipt.status, Status::Expired);
    assert_eq!(standing(&order).await?.1, None);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn a_confirmed_reservation_follows_the_money_that_goes_back(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    let product = product(9).await?;
    let confirmed = async || -> laravel::Result<Order> {
        let order = bought(&Shopper::new(&app), &product, 1).await?;
        pays(&order).await?;
        reservations::reconcile_due(10).await?;
        assert_eq!(standing(&order).await?, ("confirmed".into(), None, None));
        Ok(order)
    };
    let part = confirmed().await?;
    posts(&part, Decimal::from(1), "refund").await?;
    reservations::reconcile_due(10).await?;
    assert_eq!(
        standing(&part).await?,
        (
            "confirmed".into(),
            Some("payment_mismatch".into()),
            Some("reservation_review")
        )
    );

    let whole = confirmed().await?;
    assert_eq!(reserved(product.id).await?, 2);
    assert!(orders::cancel(&whole).await?);
    reservations::reconcile_due(10).await?;
    assert_eq!(standing(&whole).await?.1.as_deref(), Some("paid_after_cancellation"));
    posts(&whole, whole.base_grand_total.clone().unwrap(), "refund").await?;
    reservations::reconcile_due(10).await?;
    assert_eq!(standing(&whole).await?.0, "released");
    assert_eq!(warehouse.hold(1).receipt.status, Status::Released);
    assert!(warehouse.calls().last().unwrap().starts_with("cancel "));
    assert_eq!(reserved(product.id).await?, 1);
    Ok(())
}

#[laravel::test(app = with_warehouse)]
async fn an_order_paid_before_the_authority_took_over_stays_paid(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let warehouse = Warehouse::current();
    warehouse.state().covers = false;
    let product = product(5).await?;
    let (paid, unpaid) = (
        bought(&Shopper::new(&app), &product, 1).await?,
        bought(&Shopper::new(&app), &product, 1).await?,
    );
    assert_eq!(reservations::authorize_payment(paid.id).await?, Payment::Allowed);
    pays(&paid).await?;
    warehouse.state().covers = true;
    assert_eq!(reservations::authorize_payment(paid.id).await?, Payment::Settled);
    assert!(reservations::was_payable(paid.id).await?);
    assert_eq!(
        reservations::authorize_payment(unpaid.id).await?,
        Payment::Blocked("reservation_missing")
    );
    assert!(!reservations::was_payable(unpaid.id).await?);
    assert!(warehouse.calls().is_empty());
    Ok(())
}
