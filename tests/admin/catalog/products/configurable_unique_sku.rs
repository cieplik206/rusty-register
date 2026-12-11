//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ConfigurableUniqueSkuTest.php`.

use app::admin::validations::ConfigurableUniqueSku;
use app::models::product::Product;
use app::support::translator::trans;
use laravel::testing::prelude::*;
use laravel::validation::{InvalidInput, Rule, Rules, ValidationError};
use serde_json::Value;

/// `validateVariantSkus($variants, $currentIds)`: validates the posted variant skus the way the
/// product form does, against the given sibling ids. `variants.*.sku` expands to one rule per
/// posted variant, as Laravel's validator expands the wildcard; the rule reads the other posted
/// variants from the validated input, which PHP merges into the request.
async fn validate_variant_skus(variants: Value, current_ids: &[u32]) -> laravel::Result<Option<InvalidInput>> {
    let count = variants.as_array().map_or(0, Vec::len);

    let rules = (0..count).fold(Rules::new(), |rules, index| {
        rules.field(
            format!("variants.{index}.sku"),
            [Rule::custom(ConfigurableUniqueSku::new(current_ids.to_vec()))],
        )
    });

    let input = json!({ "variants": variants });

    match rules.validate(input.as_object().expect("the input is an object")).await {
        Ok(()) => Ok(None),
        Err(ValidationError::Invalid(errors)) => Ok(Some(errors)),
        Err(ValidationError::Failed(error)) => Err(error),
    }
}

// Variant SKU Uniqueness

#[laravel::test]
async fn should_accept_variant_skus_no_other_product_holds(_app: Application) -> laravel::Result<()> {
    let errors = validate_variant_skus(
        json!([
            { "sku": "alpaca-jumper-s" },
            { "sku": "alpaca-jumper-m" },
        ]),
        &[],
    )
    .await?;

    assert!(errors.is_none(), "the validator passes: {errors:?}");
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_variant_sku_another_product_already_holds(_app: Application) -> laravel::Result<()> {
    let other = Product::factory().create().await?;

    let errors = validate_variant_skus(json!([{ "sku": other.sku }]), &[]).await?;

    assert!(errors.is_some(), "the validator fails");
    Ok(())
}

#[laravel::test]
async fn should_refuse_the_same_sku_twice_within_one_submission(_app: Application) -> laravel::Result<()> {
    let errors = validate_variant_skus(
        json!([
            { "sku": "alpaca-jumper-s" },
            { "sku": "alpaca-jumper-s" },
        ]),
        &[],
    )
    .await?;

    assert!(errors.is_some(), "the validator fails");
    Ok(())
}

#[laravel::test]
async fn should_let_a_configurable_keep_the_skus_of_its_own_variants(_app: Application) -> laravel::Result<()> {
    let variant = Product::factory().create().await?;

    let errors = validate_variant_skus(json!([{ "sku": variant.sku }]), &[variant.id]).await?;

    assert!(errors.is_none(), "the validator passes: {errors:?}");
    Ok(())
}

#[laravel::test]
async fn should_report_the_taken_sku_with_the_admin_message(_app: Application) -> laravel::Result<()> {
    let other = Product::factory().create().await?;

    let errors = validate_variant_skus(json!([{ "sku": other.sku }]), &[])
        .await?
        .expect("the validator fails");

    let first = errors
        .errors()
        .get("variants.0.sku")
        .and_then(|messages| messages.first())
        .map(String::as_str);

    assert_eq!(
        first,
        Some(
            trans(
                "admin::app.catalog.products.index.already-taken",
                &[("name", "variants.0.sku")]
            )
            .as_str()
        )
    );
    Ok(())
}
