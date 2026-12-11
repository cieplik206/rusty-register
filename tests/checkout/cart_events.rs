//! Port of `packages/Webkul/Checkout/tests/Feature/CartEventsTest.php`.
//!
//! `Event::listen($name, ...)` registered part way through a test becomes a listener the test's
//! application registers up front for every event, recording an event only once the test asked
//! for it with [`Fired::record`]. `actingAs($customer)` is the customer the `Cart` facade is built
//! for.

use std::sync::{Arc, Mutex, PoisonError};

use app::checkout::cart::{Cart, CartSession};
use app::checkout::events::{
    CartDestroyed, CartDestroying, CartItemAdded, CartItemAdding, CartItemDeleted, CartItemDeleting, CartItemUpdated,
    CartItemUpdating, CartItemsTaxCalculated, CartItemsTaxCalculating, CartItemsValidated, CartItemsValidating,
    CartTotalsCollected, CartTotalsCollecting,
};
use app::customer::events::{WishlistItemCreated, WishlistItemCreating, WishlistItemUpdated, WishlistItemUpdating};
use app::models::checkout::CartItem;
use app::models::customer::Customer;
use laravel::container::Inject;
use laravel::event::Event;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;

/// The `$fired` array: the names of the events recorded since [`Fired::record`] asked for them,
/// in order, and the `base_total` each `checkout.cart.update.*` handed its listener.
#[derive(Clone, Default)]
struct Fired(Arc<Mutex<Recording>>);

#[derive(Default)]
struct Recording {
    names: Vec<&'static str>,
    fired: Vec<&'static str>,
    update_totals: Vec<(&'static str, f64)>,
}

impl Fired {
    /// `recordCartEvents($names)`: record these events from here on.
    fn record(&self, names: &[&'static str]) {
        self.recording().names.extend_from_slice(names);
    }

    fn fire(&self, name: &'static str) {
        let mut recording = self.recording();
        if recording.names.contains(&name) {
            recording.fired.push(name);
        }
    }

    fn fired(&self) -> Vec<&'static str> {
        self.recording().fired.clone()
    }

    fn update_total(&self, phase: &'static str, item: &CartItem) {
        let mut recording = self.recording();
        if recording.names.contains(&phase) {
            recording
                .update_totals
                .push((phase, item.base_total.to_f64().unwrap_or_default()));
        }
    }

    /// `$totals[$phase]`.
    fn update_totals(&self, phase: &str) -> Option<f64> {
        self.recording()
            .update_totals
            .iter()
            .rev()
            .find(|(recorded, _)| *recorded == phase)
            .map(|(_, total)| *total)
    }

    fn recording(&self) -> std::sync::MutexGuard<'_, Recording> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An application whose listeners record the cart and wishlist events into [`Fired`].
fn app_recording_cart_events() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(Fired::default());
        })
        .with_events(|events, _| {
            events
                .listen_at_dispatch(async |_: Event<CartItemAdding>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.add.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemAdded>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.add.after");
                })
                .listen_at_dispatch(async |_: Event<CartItemDeleting>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.delete.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemDeleted>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.delete.after");
                })
                .listen_at_dispatch(async |event: Event<CartItemUpdating>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.update.before");
                    fired.update_total("before", &event.item);
                })
                .listen_at_dispatch(async |event: Event<CartItemUpdated>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.update.after");
                    fired.update_total("after", &event.item);
                })
                .listen_at_dispatch(async |_: Event<CartTotalsCollecting>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.collect.totals.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemsTaxCalculating>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.items.tax.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemsTaxCalculated>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.calculate.items.tax.after");
                })
                .listen_at_dispatch(async |_: Event<CartTotalsCollected>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.collect.totals.after");
                })
                .listen_at_dispatch(async |_: Event<WishlistItemCreating>, fired: Inject<Fired>| {
                    fired.fire("customer.wishlist.create.before");
                })
                .listen_at_dispatch(async |_: Event<WishlistItemCreated>, fired: Inject<Fired>| {
                    fired.fire("customer.wishlist.create.after");
                })
                .listen_at_dispatch(async |_: Event<WishlistItemUpdating>, fired: Inject<Fired>| {
                    fired.fire("customer.wishlist.update.before");
                })
                .listen_at_dispatch(async |_: Event<WishlistItemUpdated>, fired: Inject<Fired>| {
                    fired.fire("customer.wishlist.update.after");
                })
                .listen_at_dispatch(async |_: Event<CartDestroying>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.destroy.before");
                })
                .listen_at_dispatch(async |_: Event<CartDestroyed>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.destroy.after");
                })
                .listen_at_dispatch(async |_: Event<CartItemsValidating>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.validate.items.before");
                })
                .listen_at_dispatch(async |_: Event<CartItemsValidated>, fired: Inject<Fired>| {
                    fired.fire("checkout.cart.validate.items.after");
                });
        })
        .create()
}

/// `recordCartEvents($names)`.
async fn record_cart_events(app: &Application, names: &[&'static str]) -> Fired {
    let fired = (*app.resolve::<Fired>().await).clone();

    fired.record(names);

    fired
}

/// `actAsCustomer()`: a customer to browse as, which the wishlist needs; the facade is built for
/// them.
async fn act_as_customer() -> laravel::Result<Cart> {
    let customer = Customer::factory().create().await?;

    Ok(Cart::new(CartSession::default(), Some(customer)))
}

/// A guest's facade.
fn guest_cart() -> Cart {
    Cart::new(CartSession::default(), None)
}

/// The items of the cart the facade holds, `Cart::getCart()->items`.
async fn items_of(cart: &Cart) -> laravel::Result<Vec<CartItem>> {
    cart.get_cart()
        .await?
        .expect("the facade holds a cart")
        .items()
        .get()
        .await
}

/// `Cart::getCart()->items->first()->id`.
async fn first_item_id(cart: &Cart) -> laravel::Result<u32> {
    Ok(items_of(cart).await?.first().expect("the cart holds an item").id)
}

// Adding And Removing Announce Themselves

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_a_product_going_into_the_cart_before_and_after_it_is_written(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let fired = record_cart_events(&app, &["checkout.cart.add.before", "checkout.cart.add.after"]).await;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert_eq!(fired.fired(), ["checkout.cart.add.before", "checkout.cart.add.after"]);

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_a_cart_item_being_removed_before_and_after_it_goes(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let item_id = first_item_id(&cart).await?;

    let fired = record_cart_events(&app, &["checkout.cart.delete.before", "checkout.cart.delete.after"]).await;

    cart.remove_item(item_id).await?;

    assert_eq!(
        fired.fired(),
        ["checkout.cart.delete.before", "checkout.cart.delete.after"]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_each_item_it_updates_once_per_item(app: Application) -> laravel::Result<()> {
    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&first, json!({ "product_id": first.id, "quantity": 1 }))
        .await?;

    cart.add_product(&second, json!({ "product_id": second.id, "quantity": 1 }))
        .await?;

    let items = items_of(&cart).await?;

    let fired = record_cart_events(&app, &["checkout.cart.update.before", "checkout.cart.update.after"]).await;

    let first_id = items.first().expect("the cart holds the first item").id;
    let last_id = items.last().expect("the cart holds the last item").id;

    cart.update_items(json!({ "qty": { first_id.to_string(): 2, last_id.to_string(): 3 } }))
        .await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.update.before",
            "checkout.cart.update.after",
            "checkout.cart.update.before",
            "checkout.cart.update.after",
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_hand_the_written_item_to_the_update_event_that_follows_the_write(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let item_id = first_item_id(&cart).await?;

    let totals = record_cart_events(&app, &["before", "after"]).await;

    cart.update_items(json!({ "qty": { item_id.to_string(): 3 } })).await?;

    assert_eq!(totals.update_totals("before"), Some(100.0));
    assert_eq!(totals.update_totals("after"), Some(300.0));

    Ok(())
}

// Collecting Totals Announces Its Phases In Order

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_the_totals_collection_around_the_tax_it_calculates(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(
        &app,
        &[
            "checkout.cart.collect.totals.before",
            "checkout.cart.calculate.items.tax.before",
            "checkout.cart.calculate.items.tax.after",
            "checkout.cart.collect.totals.after",
        ],
    )
    .await;

    cart.collect_totals().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.collect.totals.before",
            "checkout.cart.calculate.items.tax.before",
            "checkout.cart.calculate.items.tax.after",
            "checkout.cart.collect.totals.after",
        ]
    );

    Ok(())
}

// Moving Between The Cart And The Wishlist Announces Itself

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_a_wishlist_row_being_created_when_a_cart_item_moves_out(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = act_as_customer().await?;

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(
        &app,
        &["customer.wishlist.create.before", "customer.wishlist.create.after"],
    )
    .await;

    cart.move_to_wishlist(first_item_id(&cart).await?, 1).await?;

    assert_eq!(
        fired.fired(),
        ["customer.wishlist.create.before", "customer.wishlist.create.after"]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_the_cart_line_going_away_when_an_item_moves_to_the_wishlist(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = act_as_customer().await?;

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(&app, &["checkout.cart.delete.before", "checkout.cart.delete.after"]).await;

    cart.move_to_wishlist(first_item_id(&cart).await?, 1).await?;

    assert_eq!(
        fired.fired(),
        ["checkout.cart.delete.before", "checkout.cart.delete.after"]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_a_wishlist_row_being_updated_when_the_product_is_already_on_it(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = act_as_customer().await?;

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    cart.move_to_wishlist(first_item_id(&cart).await?, 1).await?;

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(
        &app,
        &["customer.wishlist.update.before", "customer.wishlist.update.after"],
    )
    .await;

    cart.move_to_wishlist(first_item_id(&cart).await?, 1).await?;

    assert_eq!(
        fired.fired(),
        ["customer.wishlist.update.before", "customer.wishlist.update.after"]
    );

    Ok(())
}

// The Cart's Own Removal, And The Validation That Can Cause It

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_the_cart_itself_being_destroyed(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(&app, &["checkout.cart.destroy.before", "checkout.cart.destroy.after"]).await;

    let held = cart.get_cart().await?.expect("the facade holds a cart");
    cart.remove_cart(&held).await?;

    assert_eq!(
        fired.fired(),
        ["checkout.cart.destroy.before", "checkout.cart.destroy.after"]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_the_cart_being_destroyed_once_its_last_item_has_been_removed(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let item_id = first_item_id(&cart).await?;

    let fired = record_cart_events(&app, &["checkout.cart.destroy.before", "checkout.cart.destroy.after"]).await;

    cart.remove_item(item_id).await?;

    cart.collect_totals().await?;

    assert_eq!(
        fired.fired(),
        ["checkout.cart.destroy.before", "checkout.cart.destroy.after"]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_announce_validation_around_the_items_it_may_remove(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let fired = record_cart_events(
        &app,
        &[
            "checkout.cart.validate.items.before",
            "checkout.cart.validate.items.after",
        ],
    )
    .await;

    cart.validate_items().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.validate.items.before",
            "checkout.cart.validate.items.after"
        ]
    );

    Ok(())
}

#[laravel::test(app = app_recording_cart_events)]
async fn should_let_validation_announce_itself_before_it_empties_the_cart(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    CartItem::query()
        .filter(CartItem::id.eq(first_item_id(&cart).await?))
        .delete()
        .await?;

    let held = cart.get_cart().await?.expect("the facade holds a cart");
    let fresh = app::models::checkout::Cart::query().find_or_fail(held.id).await?;
    cart.set_cart(fresh).await?;

    let fired = record_cart_events(
        &app,
        &[
            "checkout.cart.validate.items.before",
            "checkout.cart.destroy.before",
            "checkout.cart.destroy.after",
        ],
    )
    .await;

    cart.validate_items().await?;

    assert_eq!(
        fired.fired(),
        [
            "checkout.cart.validate.items.before",
            "checkout.cart.destroy.before",
            "checkout.cart.destroy.after",
        ]
    );

    Ok(())
}
