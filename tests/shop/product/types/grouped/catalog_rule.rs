//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Grouped/CatalogRuleTest.php`.

#![allow(non_snake_case)]

use app::catalog_rule::catalog_rules;
use app::events::CatalogRuleDeleting;
use app::models::product::ProductPriceIndex;
use app::product::indexers::PriceIndexer;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::assert_price;
use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::create_grouped_product;
use crate::support::shop::{Shopper, create_catalog_rule_for_pricing, listed_price};

// Discounts

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[0])
        .await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[1])
        .await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[2])
        .await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[3])
        .await
}

async fn should_apply_a_percentage_catalog_rule_to_the_associated_products_of_a_grouped_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0)
        .assert_cart_item_price(&response, 400.0, 1);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_catalog_rule_to_the_associated_products_of_a_grouped_product(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_fixed", "discount_amount": 150 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 850.0, 0)
        .assert_cart_item_price(&response, 350.0, 1);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_catalog_rule_limited_to_another_customer_group_to_a_grouped_product(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    create_catalog_rule_for_pricing(json!({ "action_type": "by_percent", "discount_amount": 20 }), &[3]).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_grouped_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 1000.0, 0);
    Ok(())
}

// Listed Price

#[laravel::test]
async fn should_reprice_the_grouped_product_as_soon_as_a_catalog_rule_discounts_its_associated_products(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    assert_price(400.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_restore_the_grouped_product_price_as_soon_as_the_catalog_rule_is_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    let catalog_rule = create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    update!(ProductPriceIndex::query().filter(ProductPriceIndex::product_id.eq(product.id)) {
        min_price: Decimal::from(400),
    })
    .await?;

    CatalogRuleDeleting {
        catalog_rule_id: catalog_rule.id,
    }
    .dispatch()
    .await?;

    catalog_rules::delete(catalog_rule.id).await?;

    assert_price(500.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_reprice_the_grouped_product_when_the_nightly_price_reindex_reprices_its_associated_products(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_grouped_product(&[1000.0, 500.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    update!(ProductPriceIndex::query().filter(ProductPriceIndex::product_id.eq(product.id)) {
        min_price: Decimal::from(500),
    })
    .await?;

    PriceIndexer.reindex_selective().await?;

    assert_price(400.0, listed_price(&product).await?, None);
    Ok(())
}
