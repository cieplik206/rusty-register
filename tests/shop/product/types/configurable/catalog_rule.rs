//! Port of `packages/Webkul/Shop/tests/Feature/Product/Types/Configurable/CatalogRuleTest.php`.

#![allow(non_snake_case)]

use app::catalog_rule::catalog_rules;
use app::events::{CatalogRuleDeleting, ProductUpdated};
use app::models::catalog_rule::CatalogRule;
use app::models::category::Category;
use app::models::product::{ProductAttributeValue, ProductPriceIndex};
use app::product::indexers::PriceIndexer;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::json;

use super::super::{attach_category, category_with_translation, first_variant};
use crate::support::assert_price;
use crate::support::datasets::CUSTOMER_GROUPS;
use crate::support::product::{create_configurable_product, fresh, get_attribute_map};
use crate::support::shop::{Shopper, create_catalog_rule_for_pricing, listed_price};

/// `catalogRuleCategory()`: a category a catalog rule condition can name.
async fn catalog_rule_category() -> laravel::Result<Category> {
    category_with_translation().await
}

/// `categoryConditionCatalogRule($operator, $category)`: a catalog rule taking 20% off the
/// products whose categories meet the operator for the category.
async fn category_condition_catalog_rule(operator: &str, category: &Category) -> laravel::Result<CatalogRule> {
    create_catalog_rule_for_pricing(
        json!({
            "action_type": "by_percent",
            "discount_amount": 20,
            "condition_type": 1,
            "conditions": [{
                "attribute": "product|category_ids",
                "operator": operator,
                "value": [category.id.to_string()],
                "attribute_type": "multiselect",
            }],
        }),
        &[1, 2, 3],
    )
    .await
}

// Discounts

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_configurable_variant__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_configurable_variant__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_configurable_variant__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_percentage_catalog_rule_to_a_configurable_variant__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_percentage_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_percentage_catalog_rule_to_a_configurable_variant(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_configurable_product(&[1000.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_configurable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 800.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_configurable_variant__dataset_every_customer_group(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[0]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_configurable_variant__dataset_guests_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[1]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_configurable_variant__dataset_general_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[2]).await
}

#[laravel::test]
async fn should_apply_a_fixed_catalog_rule_to_a_configurable_variant__dataset_wholesale_customers_only(
    app: Application,
) -> laravel::Result<()> {
    should_apply_a_fixed_catalog_rule_to_a_configurable_variant(app, CUSTOMER_GROUPS[3]).await
}

async fn should_apply_a_fixed_catalog_rule_to_a_configurable_variant(
    app: Application,
    (_, rule_groups, customer_group_id): (&str, &[u32], Option<u32>),
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_configurable_product(&[1000.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_fixed", "discount_amount": 150 }),
        rule_groups,
    )
    .await?;

    shop.act_as_customer_group(customer_group_id).await?;

    let response = shop.add_configurable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 850.0, 0);
    Ok(())
}

#[laravel::test]
async fn should_not_apply_a_catalog_rule_limited_to_another_customer_group_to_a_configurable_variant(
    app: Application,
) -> laravel::Result<()> {
    let shop = Shopper::new(&app);
    let product = create_configurable_product(&[1000.0]).await?;

    create_catalog_rule_for_pricing(json!({ "action_type": "by_percent", "discount_amount": 20 }), &[3]).await?;

    shop.act_as_customer_group(Some(2)).await?;

    let response = shop.add_configurable_product_to_cart(&product, 1).await?;
    response.assert_ok();

    shop.assert_cart_item_price(&response, 1000.0, 0);
    Ok(())
}

// Listed Price

#[laravel::test]
async fn should_reprice_the_configurable_product_as_soon_as_a_catalog_rule_discounts_its_variants(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[1000.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    assert_price(800.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_restore_the_configurable_product_price_as_soon_as_the_catalog_rule_is_deleted(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[1000.0]).await?;

    let catalog_rule = create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    update!(ProductPriceIndex::query().filter(ProductPriceIndex::product_id.eq(product.id)) {
        min_price: Decimal::from(800),
    })
    .await?;

    CatalogRuleDeleting {
        catalog_rule_id: catalog_rule.id,
    }
    .dispatch()
    .await?;

    catalog_rules::delete(catalog_rule.id).await?;

    assert_price(1000.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_reprice_the_configurable_product_when_the_nightly_price_reindex_reprices_its_variants(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[1000.0]).await?;

    create_catalog_rule_for_pricing(
        json!({ "action_type": "by_percent", "discount_amount": 20 }),
        &[1, 2, 3],
    )
    .await?;

    update!(ProductPriceIndex::query().filter(ProductPriceIndex::product_id.eq(product.id)) {
        min_price: Decimal::from(1000),
    })
    .await?;

    PriceIndexer.reindex_selective().await?;

    assert_price(800.0, listed_price(&product).await?, None);
    Ok(())
}

// Category And Inherited Conditions

#[laravel::test]
async fn should_leave_out_the_variants_of_a_configurable_product_in_a_category_a_does_not_contain_condition_excludes(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    attach_category(&product, footwear.id).await?;

    category_condition_catalog_rule("!{}", &footwear).await?;

    assert_price(1000.0, listed_price(&product).await?, None);
    assert_price(1000.0, listed_price(&first_variant(&product)).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_discount_the_variants_of_a_configurable_product_in_a_category_a_contains_condition_includes(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    attach_category(&product, footwear.id).await?;

    category_condition_catalog_rule("{}", &footwear).await?;

    assert_price(800.0, listed_price(&product).await?, None);
    assert_price(800.0, listed_price(&first_variant(&product)).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_leave_out_a_variant_placed_in_an_excluded_category_even_when_its_configurable_product_is_not_in_it(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    let variant = first_variant(&product);

    attach_category(&variant, footwear.id).await?;

    category_condition_catalog_rule("!{}", &footwear).await?;

    assert_price(1000.0, listed_price(&variant).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_leave_out_a_variant_listed_in_another_category_when_its_configurable_product_is_in_an_excluded_category(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let sale = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    attach_category(&product, footwear.id).await?;

    let variant = first_variant(&product);

    attach_category(&variant, sale.id).await?;

    category_condition_catalog_rule("!{}", &footwear).await?;

    assert_price(1000.0, listed_price(&variant).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_discount_a_variant_placed_in_an_included_category_even_when_its_configurable_product_is_not_in_it(
    _app: Application,
) -> laravel::Result<()> {
    let sale = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    let variant = first_variant(&product);

    attach_category(&variant, sale.id).await?;

    category_condition_catalog_rule("{}", &sale).await?;

    assert_price(800.0, listed_price(&variant).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_match_a_variant_by_a_value_only_its_configurable_product_carries(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_configurable_product(&[1000.0]).await?;

    let variant = first_variant(&product);

    let product_number = get_attribute_map().await?["product_number"].clone();

    ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(variant.id))
        .filter(ProductAttributeValue::attribute_id.eq(product_number.id))
        .delete()
        .await?;

    let number = format!("PN-{}", product.id);

    create!(ProductAttributeValue {
        product_id: product.id,
        attribute_id: product_number.id,
        text_value: number.clone(),
        unique_id: format!("{}|{}", product.id, product_number.id),
    })
    .await?;

    create_catalog_rule_for_pricing(
        json!({
            "action_type": "by_percent",
            "discount_amount": 20,
            "condition_type": 1,
            "conditions": [{
                "attribute": "product|product_number",
                "operator": "==",
                "value": number,
                "attribute_type": "text",
            }],
        }),
        &[1, 2, 3],
    )
    .await?;

    assert_price(800.0, listed_price(&variant).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_reprice_the_variants_when_their_configurable_product_moves_into_an_excluded_category(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    category_condition_catalog_rule("!{}", &footwear).await?;

    attach_category(&product, footwear.id).await?;

    ProductUpdated {
        product: fresh(&product).await?,
    }
    .dispatch()
    .await?;

    assert_price(1000.0, listed_price(&product).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_reprice_a_variant_and_its_configurable_product_when_the_variant_moves_into_an_excluded_category(
    _app: Application,
) -> laravel::Result<()> {
    let footwear = catalog_rule_category().await?;

    let product = create_configurable_product(&[1000.0]).await?;

    let variant = first_variant(&product);

    category_condition_catalog_rule("!{}", &footwear).await?;

    attach_category(&variant, footwear.id).await?;

    ProductUpdated {
        product: fresh(&variant).await?,
    }
    .dispatch()
    .await?;

    assert_price(1000.0, listed_price(&variant).await?, None);
    assert_price(1000.0, listed_price(&product).await?, None);
    Ok(())
}
