//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CompositeCartAtomicityTest.php`.

use app::checkout::cart::{Cart as CartFacade, CartSession};
use app::models::checkout::CartItem;
use laravel::event::Event;
use laravel::model::Created;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_bundle_product;

/// `failOnFirstChildCartItem()`: the first child item of a composite product fails to be written,
/// the way a database error or a throwing observer would, leaving the parent already written.
/// PHP throws from a `CartItem::creating` callback; here a listener at dispatch of the item's
/// `Created` event fails the write inside the cart's transaction.
fn fail_on_first_child_cart_item() -> Application {
    app::testing::configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |event: Event<Created<CartItem>>| {
                if event.model.parent_id.is_some() {
                    return Err(laravel::Error::msg("child item refused"));
                }

                Ok(())
            });
        })
        .create()
}

// Adding A Composite Product

#[laravel::test(app = fail_on_first_child_cart_item)]
async fn should_leave_no_cart_item_behind_when_a_composite_child_cannot_be_written(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_bundle_product(&[100.0, 200.0]).await?;

    let options = &product.bundle_options[0];

    let added = CartFacade::new(CartSession::default(), None)
        .add_product(
            &product,
            json!({
                "product_id": product.id,
                "quantity": 1,
                "bundle_options": {
                    options.id.to_string(): [options.bundle_option_products[0].id],
                },
            }),
        )
        .await;

    assert!(added.is_err(), "Adding the bundle should fail.");

    assert_eq!(
        CartItem::query()
            .filter(CartItem::product_id.eq(product.id))
            .count()
            .await?,
        0
    );
    Ok(())
}

#[laravel::test]
async fn should_write_the_parent_and_its_children_together_when_nothing_fails(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_bundle_product(&[100.0, 200.0]).await?;

    let options = &product.bundle_options[0];

    CartFacade::new(CartSession::default(), None)
        .add_product(
            &product,
            json!({
                "product_id": product.id,
                "quantity": 1,
                "bundle_options": {
                    options.id.to_string(): [options.bundle_option_products[0].id],
                },
            }),
        )
        .await?;

    let parent = CartItem::query()
        .filter(CartItem::product_id.eq(product.id))
        .first_or_fail()
        .await?;

    assert!(
        CartItem::query()
            .filter(CartItem::parent_id.eq(parent.id))
            .count()
            .await?
            > 0
    );
    Ok(())
}
