//! Port of `packages/Webkul/Checkout/tests/Feature/CartStateTest.php`.
//!
//! `session()` is the [`CartSession`] the `Cart` facade was built over, and
//! `app()->forgetInstance(Cart::class); app(Cart::class)` is a new facade over that session.

use std::sync::atomic::{AtomicBool, Ordering};

use app::checkout::cart::{self, Cart, CartSession};
use app::checkout::events::CartShippingTaxCalculated;
use app::models::checkout::Cart as CartModel;
use app::models::customer::Customer;
use app::support::translator::trans;
use laravel::container::Inject;
use laravel::event::Event;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::{create_simple_product, set_product_stock};

/// Whether `deleteCartWhileCollectingTotals()` was called: from then on the cart row is deleted
/// from under the facade once its shipping tax is calculated.
#[derive(Default)]
struct DeleteCartWhileCollectingTotals(AtomicBool);

/// An application whose `checkout.cart.calculate.shipping.tax.after` listener deletes the cart
/// row once [`delete_cart_while_collecting_totals`] armed it.
fn app_deleting_the_cart_while_collecting_totals() -> Application {
    app::testing::configure()
        .with_services(|app| {
            app.instance(DeleteCartWhileCollectingTotals::default());
        })
        .with_events(|events, _| {
            events.listen_at_dispatch(
                async |event: Event<CartShippingTaxCalculated>, armed: Inject<DeleteCartWhileCollectingTotals>| {
                    if armed.0.load(Ordering::SeqCst) {
                        CartModel::query()
                            .filter(CartModel::id.eq(event.cart.id))
                            .delete()
                            .await
                            .expect("the cart row is deleted");
                    }
                },
            );
        })
        .create()
}

/// `deleteCartWhileCollectingTotals()`: delete the cart row from under the facade part way
/// through collecting its totals.
async fn delete_cart_while_collecting_totals(app: &Application) {
    app.resolve::<DeleteCartWhileCollectingTotals>()
        .await
        .0
        .store(true, Ordering::SeqCst);
}

/// A guest's facade over a fresh session, and that session.
fn guest_cart() -> (Cart, CartSession) {
    let session = CartSession::default();

    (Cart::new(session.clone(), None), session)
}

/// `Cart::getCart()->id`.
async fn held_cart_id(cart: &Cart) -> laravel::Result<u32> {
    Ok(cart.get_cart().await?.expect("the facade holds a cart").id)
}

/// `session()->get('cart')->id`.
fn session_cart_id(session: &CartSession) -> Option<u64> {
    session.get("cart").and_then(|cart| cart["id"].as_u64())
}

// Reloading A Cart Whose Row Has Gone

#[laravel::test]
async fn should_hold_no_cart_and_keep_no_session_key_once_the_row_it_pointed_at_has_gone(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert!(session.has("cart"));

    CartModel::query()
        .filter(CartModel::id.eq(held_cart_id(&cart).await?))
        .delete()
        .await?;

    cart.refresh_cart().await?;

    assert!(cart.get_cart().await?.is_none());
    assert!(!session.has("cart"));

    Ok(())
}

// Adopting A Guest Cart On Login

#[laravel::test]
async fn should_hold_the_adopted_cart_after_a_login_with_no_cart_of_its_own(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let guest_cart_id = held_cart_id(&cart).await?;

    let customer = Customer::factory().create().await?;

    cart.merge_cart(&customer).await?;

    let held = cart.get_cart().await?;

    let held = held.expect("the facade holds the adopted cart");
    assert_eq!(held.id, guest_cart_id);
    assert_eq!(held.customer_id, Some(customer.id));
    assert_eq!(held.is_guest.map(i32::from), Some(0));
    assert!(!session.has("cart"));

    Ok(())
}

// A Guest Session Never Picks Up Someone's Cart

#[laravel::test]
async fn should_refuse_to_load_a_cart_that_belongs_to_a_customer_from_a_guest_session_key(
    _app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let customer_cart = create!(CartModel::factory() {
        customer_id: customer.id,
        is_guest: false,
        is_active: true,
    })
    .await?;

    let session = CartSession::default();
    session.put("cart", json!({ "id": customer_cart.id }));

    assert!(Cart::new(session, None).get_cart().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn should_hold_no_cart_when_the_session_key_is_not_the_shape_the_cart_writes(
    _app: Application,
) -> laravel::Result<()> {
    let session = CartSession::default();
    session.put("cart", json!(12345));

    assert!(Cart::new(session.clone(), None).get_cart().await?.is_none());
    assert!(!session.has("cart"));

    Ok(())
}

// A Session Key The Merge Must Refuse As Firmly As The Load Does

#[laravel::test]
async fn should_refuse_to_merge_a_session_cart_that_has_been_deactivated(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let stranded_id = held_cart_id(&cart).await?;

    update!(CartModel::query().filter(CartModel::id.eq(stranded_id)) { is_active: false }).await?;

    cart.merge_cart(&Customer::factory().create().await?).await?;

    assert!(!session.has("cart"));

    app.assert_database_has(
        "cart",
        json!({
            "id": stranded_id,
            "customer_id": null,
            "is_active": false,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn should_refuse_to_merge_a_session_cart_that_already_belongs_to_a_customer(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let stranded_id = held_cart_id(&cart).await?;

    let owner = Customer::factory().create().await?;

    update!(CartModel::query().filter(CartModel::id.eq(stranded_id)) {
        customer_id: owner.id,
        is_guest: false,
    })
    .await?;

    cart.merge_cart(&Customer::factory().create().await?).await?;

    assert!(!session.has("cart"));

    app.assert_database_has(
        "cart",
        json!({
            "id": stranded_id,
            "customer_id": owner.id,
        }),
    )
    .await;

    Ok(())
}

// Isolated Buy Now Carts

#[laravel::test]
async fn should_create_an_isolated_buy_now_cart_and_mirror_its_product_into_the_basket(
    app: Application,
) -> laravel::Result<()> {
    let basket_product = create_simple_product(json!({})).await?;

    let buy_now_product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(
        &basket_product,
        json!({ "product_id": basket_product.id, "quantity": 1 }),
    )
    .await?;

    let basket_id = held_cart_id(&cart).await?;

    let buy_now_cart = cart
        .create_buy_now_cart(
            &buy_now_product,
            json!({ "product_id": buy_now_product.id, "quantity": 1 }),
        )
        .await?;

    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(basket_id));
    assert_ne!(buy_now_cart.id, basket_id);
    assert!(buy_now_cart.is_buy_now.unwrap_or_default());
    assert!(!buy_now_cart.is_active.unwrap_or_default());

    app.assert_database_has("cart", json!({ "id": basket_id, "is_active": true }))
        .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": buy_now_cart.id, "product_id": buy_now_product.id }),
    )
    .await;

    app.assert_database_missing(
        "cart_items",
        json!({ "cart_id": buy_now_cart.id, "product_id": basket_product.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_id, "product_id": basket_product.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_id, "product_id": buy_now_product.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn should_subtract_only_the_bought_quantity_from_a_basket_line_the_buy_now_shares(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 2 }))
        .await?;

    let basket_id = held_cart_id(&cart).await?;

    let buy_now_cart = cart
        .create_buy_now_cart(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_id, "product_id": product.id, "quantity": 3 }),
    )
    .await;

    cart.remove_buy_now_items_from_basket(buy_now_cart.id).await?;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_id, "product_id": product.id, "quantity": 2 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn should_keep_every_buy_now_cart_independent_of_the_others(app: Application) -> laravel::Result<()> {
    let basket_product = create_simple_product(json!({})).await?;

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(
        &basket_product,
        json!({ "product_id": basket_product.id, "quantity": 1 }),
    )
    .await?;

    let basket_id = held_cart_id(&cart).await?;

    let first_buy_now = cart
        .create_buy_now_cart(&first, json!({ "product_id": first.id, "quantity": 1 }))
        .await?;

    let second_buy_now = cart
        .create_buy_now_cart(&second, json!({ "product_id": second.id, "quantity": 1 }))
        .await?;

    assert_ne!(first_buy_now.id, second_buy_now.id);
    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(basket_id));

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": first_buy_now.id, "product_id": first.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": second_buy_now.id, "product_id": second.id }),
    )
    .await;

    app.assert_database_missing(
        "cart_items",
        json!({ "cart_id": first_buy_now.id, "product_id": second.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn should_resolve_a_buy_now_cart_the_visitor_owns_and_refuse_one_it_does_not(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    let buy_now_cart = cart
        .create_buy_now_cart(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert!(cart.use_buy_now_cart(buy_now_cart.id).await?);
    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(buy_now_cart.id));

    let stranger = create!(CartModel::factory() {
        is_active: false,
        is_buy_now: true,
    })
    .await?;

    assert!(!cart.use_buy_now_cart(stranger.id).await?);

    Ok(())
}

#[laravel::test]
async fn should_refuse_to_use_an_ordinary_basket_as_a_buy_now_cart(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    assert!(!cart.use_buy_now_cart(held_cart_id(&cart).await?).await?);

    Ok(())
}

#[laravel::test]
async fn should_hand_the_basket_back_untouched_when_a_buy_now_add_fails(app: Application) -> laravel::Result<()> {
    let basket_product = create_simple_product(json!({})).await?;

    let out_of_stock = set_product_stock(&create_simple_product(json!({})).await?, 0).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(
        &basket_product,
        json!({ "product_id": basket_product.id, "quantity": 1 }),
    )
    .await?;

    let basket_id = held_cart_id(&cart).await?;

    assert!(
        cart.create_buy_now_cart(&out_of_stock, json!({ "product_id": out_of_stock.id, "quantity": 1 }),)
            .await
            .is_err()
    );

    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(basket_id));

    app.assert_database_has("cart", json!({ "id": basket_id, "is_active": true }))
        .await;

    app.assert_database_missing("cart_items", json!({ "product_id": out_of_stock.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn should_deactivate_a_buy_now_cart_without_dropping_the_basket_pointer(app: Application) -> laravel::Result<()> {
    let basket_product = create_simple_product(json!({})).await?;

    let buy_now_product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(
        &basket_product,
        json!({ "product_id": basket_product.id, "quantity": 1 }),
    )
    .await?;

    let basket_id = held_cart_id(&cart).await?;

    let buy_now_cart = cart
        .create_buy_now_cart(
            &buy_now_product,
            json!({ "product_id": buy_now_product.id, "quantity": 1 }),
        )
        .await?;

    cart.use_buy_now_cart(buy_now_cart.id).await?;

    cart.deactivate_cart().await?;

    assert_eq!(session_cart_id(&session), Some(u64::from(basket_id)));

    app.assert_database_has("cart", json!({ "id": basket_id, "is_active": true }))
        .await;

    Ok(())
}

#[laravel::test]
async fn should_never_point_the_session_basket_key_at_a_buy_now_cart_it_is_set_to(
    _app: Application,
) -> laravel::Result<()> {
    let basket_product = create_simple_product(json!({})).await?;

    let buy_now_product = create_simple_product(json!({})).await?;

    let (cart, session) = guest_cart();

    cart.add_product(
        &basket_product,
        json!({ "product_id": basket_product.id, "quantity": 1 }),
    )
    .await?;

    let basket_id = held_cart_id(&cart).await?;

    let buy_now_cart = cart
        .create_buy_now_cart(
            &buy_now_product,
            json!({ "product_id": buy_now_product.id, "quantity": 1 }),
        )
        .await?;

    cart.set_cart(buy_now_cart.clone()).await?;

    assert_eq!(session_cart_id(&session), Some(u64::from(basket_id)));
    assert_eq!(cart.get_cart().await?.map(|cart| cart.id), Some(buy_now_cart.id));

    Ok(())
}

#[laravel::test]
async fn should_round_trip_a_buy_now_token_and_refuse_a_tampered_or_missing_one(
    _app: Application,
) -> laravel::Result<()> {
    let token = cart::buy_now_token(42)?;

    assert_ne!(token, "42");
    assert_eq!(cart::parse_buy_now_token(Some(&token)), Some(42));
    assert_eq!(cart::parse_buy_now_token(Some("not-a-real-token")), None);
    assert_eq!(cart::parse_buy_now_token(None), None);

    Ok(())
}

// The Row Going Away Part Way Through Collecting Totals

#[laravel::test(app = app_deleting_the_cart_while_collecting_totals)]
async fn should_stop_collecting_totals_once_the_row_has_gone_rather_than_total_a_cart_it_no_longer_holds(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    delete_cart_while_collecting_totals(&app).await;

    let _: &Cart = cart.collect_totals().await?;
    assert!(cart.get_cart().await?.is_none());

    Ok(())
}

#[laravel::test(app = app_deleting_the_cart_while_collecting_totals)]
async fn should_report_an_empty_cart_when_the_row_goes_while_the_product_it_is_adding_is_being_totalled(
    app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    delete_cart_while_collecting_totals(&app).await;

    let (cart, _session) = guest_cart();

    let error = cart
        .add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await
        .expect_err("the product was added to a cart whose row went away");

    let message = format!("{error:#}");
    assert!(
        message.contains(&trans("shop::app.checkout.cart.index.empty-product", &[])),
        "{message}"
    );

    Ok(())
}

// Activating A Cart By Id

#[laravel::test]
async fn should_activate_nothing_when_the_id_belongs_to_no_cart(_app: Application) -> laravel::Result<()> {
    let max_id: Option<u32> = CartModel::query().max(CartModel::id).await?;
    let missing_id = max_id.unwrap_or_default() + 1000;

    let (cart, _session) = guest_cart();

    cart.activate_cart(missing_id).await?;

    assert!(cart.get_cart().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn should_hold_the_cart_it_activates_again_after_a_deactivation(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let cart_id = held_cart_id(&cart).await?;

    cart.deactivate_cart().await?;

    cart.activate_cart(cart_id).await?;

    let held = cart.get_cart().await?;
    assert_eq!(held.as_ref().map(|cart| cart.id), Some(cart_id));
    assert_eq!(held.and_then(|cart| cart.is_active).map(i32::from), Some(1));

    Ok(())
}

// Removing An Item That Has Already Gone

#[laravel::test]
async fn should_remove_an_item_once_and_answer_false_the_second_time_it_is_asked(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let (cart, _session) = guest_cart();

    cart.add_product(&product, json!({ "product_id": product.id, "quantity": 1 }))
        .await?;

    let held = cart.get_cart().await?.expect("the facade holds a cart");
    let item_id = held.items().first().await?.expect("the cart holds the item").id;

    assert!(cart.remove_item(item_id).await?);
    assert!(!cart.remove_item(item_id).await?);

    Ok(())
}
