//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/SelectedOptionOwnershipTest.php`.

use app::checkout::cart::{Cart as CartFacade, CartSession};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{cart_items, dec, float};
use crate::support::product::{create_bundle_product, create_configurable_product, create_simple_product};

// A Configurable Is Priced Only By Its Own Variants

#[laravel::test]
async fn should_refuse_a_configurable_option_that_is_not_one_of_the_product_s_variants(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[500.0, 900.0]).await?;

    let foreign = create_simple_product(json!({ "price": { "float_value": 1 } })).await?;

    assert!(!configurable.variants.iter().any(|variant| variant.id == foreign.id));

    let facade = CartFacade::new(CartSession::default(), None);

    let added = facade
        .add_product(
            &configurable,
            json!({
                "product_id": configurable.id,
                "quantity": 1,
                "selected_configurable_option": foreign.id,
            }),
        )
        .await;

    assert!(added.is_err(), "Adding a foreign option should fail.");

    assert!(facade.get_cart().await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_still_add_a_configurable_by_one_of_its_own_variants(_app: Application) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[500.0, 900.0]).await?;

    let variant = &configurable.variants[0];

    let facade = CartFacade::new(CartSession::default(), None);

    facade
        .add_product(
            &configurable,
            json!({
                "product_id": configurable.id,
                "quantity": 1,
                "selected_configurable_option": variant.id.to_string(),
            }),
        )
        .await?;

    let cart = facade
        .get_cart()
        .await?
        .ok_or_else(|| laravel::Error::msg("There is no cart."))?;

    let parent = cart_items(&cart)
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| laravel::Error::msg("The cart has no items."))?;

    assert_eq!(dec(&parent.base_price), float(&variant.attribute_value("price").await?));
    Ok(())
}

// A Bundle Is Priced Only By Its Own Options

#[laravel::test]
async fn should_refuse_a_bundle_option_belonging_to_another_bundle(_app: Application) -> laravel::Result<()> {
    let bundle = create_bundle_product(&[900.0]).await?;

    let other = create_bundle_product(&[1.0]).await?;

    let foreign_option = &other.bundle_options[0];

    assert!(
        !bundle
            .bundle_options
            .iter()
            .any(|option| option.id == foreign_option.id)
    );

    let facade = CartFacade::new(CartSession::default(), None);

    let added = facade
        .add_product(
            &bundle,
            json!({
                "product_id": bundle.id,
                "quantity": 1,
                "bundle_options": {
                    foreign_option.id.to_string(): [foreign_option.bundle_option_products[0].id],
                },
            }),
        )
        .await;

    assert!(added.is_err(), "Adding a foreign bundle option should fail.");

    assert!(facade.get_cart().await?.is_none());
    Ok(())
}

#[laravel::test]
async fn should_still_add_a_bundle_by_one_of_its_own_options(_app: Application) -> laravel::Result<()> {
    let bundle = create_bundle_product(&[900.0]).await?;

    let option = &bundle.bundle_options[0];

    let facade = CartFacade::new(CartSession::default(), None);

    facade
        .add_product(
            &bundle,
            json!({
                "product_id": bundle.id,
                "quantity": 1,
                "bundle_options": {
                    option.id.to_string(): [option.bundle_option_products[0].id],
                },
            }),
        )
        .await?;

    let cart = facade
        .get_cart()
        .await?
        .ok_or_else(|| laravel::Error::msg("There is no cart."))?;

    assert_eq!(cart.grand_total.as_ref().map(dec).unwrap_or_default(), 900.0);
    Ok(())
}

#[laravel::test]
async fn only_the_selected_child_reprices_the_parent(_app: Application) -> laravel::Result<()> {
    use app::product::{indexers::PriceIndexer, repository};
    let product = create_configurable_product(&[18.0, 25.0]).await?;
    let chosen = product.variants[1].id;
    let other = product.variants[0].id;
    let facade = CartFacade::new(CartSession::default(), None);
    let cart = facade
        .add_product(
            &product,
            json!({"product_id":product.id,"quantity":2,"selected_configurable_option":chosen}),
        )
        .await?;
    let original = cart_items(&cart).await?.remove(0);
    assert_eq!(dec(&original.base_total), 50.0);
    for (id, price, total) in [(other, 10, 50.0), (chosen, 27, 54.0)] {
        repository::update_with(json!({"price":price}), id, &["price"], &[]).await?;
        PriceIndexer.reindex_products(&[id]).await?;
        let preview = facade.quote().await?.unwrap();
        assert_eq!(preview.items.len(), 1);
        assert_eq!(dec(&preview.items[0].base_total), total);
        assert_eq!(cart_items(&cart).await?[0].base_total, original.base_total);
    }
    facade.collect_totals().await?;
    assert_eq!(dec(&cart_items(&cart).await?[0].base_total), 54.0);
    Ok(())
}
