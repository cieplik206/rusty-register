//! Port of `packages/Webkul/Rule/tests/Unit/ValidatorTest.php`.
//!
//! `CartRule::factory()->make([...])` has no unsaved counterpart in the factories, so the rule is
//! created; the validator only reads its conditions and condition type.

use app::models::attribute::Attribute;
use app::models::cart_rule::CartRule;
use app::models::category::Category;
use app::models::checkout::{Cart, CartPayment};
use app::models::product::{Product, ProductAttributeValue};
use app::rule::validator::{RuleEntity, Validator};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::{create_configurable_product, create_simple_product, decimal};

/// `ruleWith($conditions, $conditionType)`: a rule holding the conditions, which must all match
/// (`1`) or any of which may match (`2`).
async fn rule_with(conditions: Vec<Value>, condition_type: i8) -> laravel::Result<CartRule> {
    create!(CartRule::factory() {
        conditions: Value::Array(conditions),
        condition_type: condition_type,
    })
    .await
}

/// `condition($attribute, $operator, $value, $type)`: a condition comparing the attribute with
/// the value.
fn condition(attribute: &str, operator: &str, value: Value, r#type: &str) -> Value {
    json!({
        "attribute": attribute,
        "operator": operator,
        "value": value,
        "attribute_type": r#type,
    })
}

/// `$product->sku`.
fn sku(product: &Product) -> Value {
    json!(product.sku)
}

/// `$configurable->variants->first()`.
async fn first_variant(configurable: &Product) -> laravel::Result<Product> {
    Product::query()
        .filter(Product::parent_id.eq(configurable.id))
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("the configurable product has no variant"))
}

/// `it('should compare an attribute value with a condition')`.
fn assert_compares(operator: &str, attribute_value: Value, condition_value: Value, expected: bool) {
    let result = Validator.validate_attribute(
        &condition("product|name", operator, condition_value, "text"),
        &attribute_value,
    );

    assert_eq!(result, expected);
}

// Operators

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_equal_values_match_with(_app: Application) {
    assert_compares("==", json!("10"), json!("10"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_different_values_do_not_match_with(
    _app: Application,
) {
    assert_compares("==", json!("10"), json!("5"), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_different_values_match_with(_app: Application) {
    assert_compares("!=", json!("10"), json!("5"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_equal_values_do_not_match_with(_app: Application) {
    assert_compares("!=", json!("10"), json!("10"), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_larger_value_matches_with(_app: Application) {
    assert_compares(">=", json!(10), json!(5), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_smaller_value_does_not_match_with(
    _app: Application,
) {
    assert_compares(">=", json!(4), json!(5), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_smaller_value_matches_with(_app: Application) {
    assert_compares("<", json!(4), json!(5), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_an_equal_value_does_not_match_with(
    _app: Application,
) {
    assert_compares("<", json!(5), json!(5), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_an_equal_value_matches_with(_app: Application) {
    assert_compares("<=", json!(5), json!(5), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_larger_value_does_not_match_with(
    _app: Application,
) {
    assert_compares("<=", json!(6), json!(5), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_larger_value_matches_with_2(_app: Application) {
    assert_compares(">", json!(6), json!(5), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_an_equal_value_does_not_match_with_2(
    _app: Application,
) {
    assert_compares(">", json!(5), json!(5), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_substring_matches_with(_app: Application) {
    assert_compares("{}", json!("red running shoe"), json!("shoe"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_missing_substring_does_not_match_with(
    _app: Application,
) {
    assert_compares("{}", json!("red running shoe"), json!("boot"), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_missing_substring_matches_with(
    _app: Application,
) {
    assert_compares("!{}", json!("red running shoe"), json!("boot"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_any_of_several_substrings_matches_with(
    _app: Application,
) {
    assert_compares("{}", json!("red running shoe"), json!(["boot", "shoe"]), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_lists_sharing_a_value_match_with(
    _app: Application,
) {
    assert_compares("==", json!(["1", "2"]), json!(["2", "3"]), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_lists_sharing_nothing_do_not_match_with(
    _app: Application,
) {
    assert_compares("==", json!(["1", "2"]), json!(["3"]), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_single_item_list_matches_its_value_with(
    _app: Application,
) {
    assert_compares("==", json!(["5"]), json!("5"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_multi_item_list_does_not_match_a_single_value_with(
    _app: Application,
) {
    assert_compares("==", json!(["5", "6"]), json!("5"), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_list_holding_the_value_matches_with(
    _app: Application,
) {
    assert_compares("{}", json!(["1", "2"]), json!("2"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_nested_list_holding_the_value_matches_with(
    _app: Application,
) {
    assert_compares("{}", json!([["1"], ["2"]]), json!("2"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_list_missing_the_value_matches_with(
    _app: Application,
) {
    assert_compares("!{}", json!(["1", "2"]), json!("3"), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_lists_sharing_a_value_match_with_2(
    _app: Application,
) {
    assert_compares("{}", json!(["1", "2"]), json!(["2"]), true);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_list_can_not_be_ordered_with(_app: Application) {
    assert_compares("<=", json!(["1"]), json!(5), false);
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_compare_an_attribute_value_with_a_condition__dataset_a_list_can_not_be_compared_with_a_plain_value_with(
    _app: Application,
) {
    assert_compares("==", json!("5"), json!(["5"]), false);
}

// Matching Rules

#[laravel::test]
async fn should_hold_when_every_condition_matches_under_match_all(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 150 } })).await?;

    let rule = rule_with(
        vec![
            condition("product|price", ">=", json!(100), "price"),
            condition("product|sku", "==", sku(&product), "text"),
        ],
        1,
    )
    .await?;

    assert!(Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_fail_as_soon_as_one_condition_misses_under_match_all(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 150 } })).await?;

    let rule = rule_with(
        vec![
            condition("product|price", ">=", json!(200), "price"),
            condition("product|sku", "==", sku(&product), "text"),
        ],
        1,
    )
    .await?;

    assert!(!Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_hold_when_any_condition_matches_under_match_any(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 150 } })).await?;

    let rule = rule_with(
        vec![
            condition("product|price", ">=", json!(200), "price"),
            condition("product|sku", "==", sku(&product), "text"),
        ],
        2,
    )
    .await?;

    assert!(Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_fail_when_no_condition_matches_under_match_any(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 150 } })).await?;

    let rule = rule_with(
        vec![
            condition("product|price", ">=", json!(200), "price"),
            condition("product|sku", "==", json!("another-sku"), "text"),
        ],
        2,
    )
    .await?;

    assert!(!Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_hold_for_a_rule_without_conditions(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let rule = rule_with(vec![], 1).await?;

    assert!(Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_skip_a_condition_that_has_no_value(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 150 } })).await?;

    let rule = rule_with(vec![condition("product|price", ">=", Value::Null, "price")], 1).await?;

    assert!(Validator.validate(&rule, RuleEntity::Product(&product)).await?);

    Ok(())
}

#[laravel::test]
async fn should_only_weigh_cart_conditions_when_the_entity_is_a_cart(_app: Application) -> laravel::Result<()> {
    let cart = create!(Cart::factory() {
        sub_total: decimal(500.0),
        base_sub_total: decimal(500.0),
    })
    .await?;

    let rule = rule_with(
        vec![
            condition("product|price", ">=", json!(1000), "price"),
            condition("cart|base_sub_total", ">=", json!(100), "price"),
        ],
        1,
    )
    .await?;

    assert!(Validator.validate(&rule, RuleEntity::Cart(&cart)).await?);

    Ok(())
}

// Attribute Values

#[laravel::test]
async fn should_read_the_payment_method_and_the_shipping_carrier_of_a_cart(_app: Application) -> laravel::Result<()> {
    let cart = create!(Cart::factory() { shipping_method: "flatrate_flatrate" }).await?;

    create!(CartPayment::factory() {
        cart_id: cart.id,
        method: "moneytransfer",
    })
    .await?;

    let validator = Validator;

    assert_eq!(
        validator
            .get_attribute_value(
                &condition("cart|payment_method", "==", json!(""), "text"),
                RuleEntity::Cart(&cart),
            )
            .await?,
        json!("moneytransfer")
    );
    assert_eq!(
        validator
            .get_attribute_value(
                &condition("cart|shipping_method", "==", json!(""), "text"),
                RuleEntity::Cart(&cart),
            )
            .await?,
        json!("flatrate")
    );
    assert_eq!(
        validator
            .get_attribute_value(
                &condition("cart|postcode", "==", json!(""), "text"),
                RuleEntity::Cart(&cart),
            )
            .await?,
        Value::Null
    );

    Ok(())
}

#[laravel::test]
async fn should_read_the_categories_of_a_variant_from_its_configurable_product_as_well(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0]).await?;

    let category = Category::factory().has_translations().create().await?;

    db::table("product_categories")
        .insert(values! { product_id: configurable.id, category_id: category.id })
        .await?;

    let variant = first_variant(&configurable).await?;

    let category_ids = Validator
        .get_attribute_value(
            &condition("product|category_ids", "{}", json!([]), "multiselect"),
            RuleEntity::Product(&variant),
        )
        .await?;

    assert!(
        category_ids
            .as_array()
            .is_some_and(|ids| ids.contains(&json!(category.id))),
        "{category_ids}"
    );

    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_configurable_product_for_an_attribute_the_variant_leaves_empty(
    _app: Application,
) -> laravel::Result<()> {
    let configurable = create_configurable_product(&[100.0]).await?;

    let cost_id = Attribute::query()
        .filter(Attribute::code.eq("cost"))
        .first()
        .await?
        .map(|attribute| attribute.id)
        .expect("the cost attribute is seeded");

    create!(ProductAttributeValue::factory() {
        product_id: configurable.id,
        attribute_id: cost_id,
        float_value: decimal(42.0),
    })
    .await?;

    let variant = first_variant(&configurable).await?;

    assert_eq!(variant.attribute_value("cost").await?, Value::Null);

    let cost = Validator
        .get_attribute_value(
            &condition("product|cost", ">=", json!(1), "price"),
            RuleEntity::Product(&variant),
        )
        .await?;
    let cost = match &cost {
        Value::String(text) => text.parse().unwrap_or_default(),
        other => other.as_f64().unwrap_or_default(),
    };

    assert_eq!(cost, 42.0);

    Ok(())
}
