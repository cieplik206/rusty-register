//! Port of `Core/tests/Unit/ProductsPerPageTest.php`.

use app::product::toolbar::{self, DEFAULT_LIMITS};
use app::support::core::rules::CommaSeparatedInteger;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::set_config;

const PRODUCTS_PER_PAGE: &str = "catalog.products.storefront.products_per_page";

// ============================================================================
// Validation Rule
// ============================================================================

macro_rules! comma_separated_integer_tests {
    ($($test:ident: $value:literal => $accepted:literal,)*) => {$(
        #[laravel::test]
        async fn $test(_app: Application) {
            let rule = CommaSeparatedInteger;

            assert_eq!(rule.is_comma_separated_integer("products_per_page", $value), $accepted);
        }
    )*};
}

comma_separated_integer_tests! {
    should_accept_a_comma_separated_list_of_integers__12_24_36_48: "12,24,36,48" => true,
    should_accept_a_comma_separated_list_of_integers__10_20: "10, 20" => true,
    should_accept_a_comma_separated_list_of_integers__5: "5" => true,
}

comma_separated_integer_tests! {
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__ten_twenty: "ten, twenty" => false,
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__12_24: "12,,24" => false,
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__empty: "" => false,
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__12_5: "12.5" => false,
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__4: "-4" => false,
    should_reject_anything_that_is_not_a_comma_separated_list_of_integers__abc: "abc" => false,
}

// ============================================================================
// Toolbar Limits
// ============================================================================

#[laravel::test]
async fn should_fall_back_to_the_default_page_sizes_when_none_are_configured(_app: Application) -> laravel::Result<()> {
    set_config(&[(PRODUCTS_PER_PAGE, json!(""))]).await?;

    assert_eq!(toolbar::available_limits().await?, DEFAULT_LIMITS.to_vec());
    Ok(())
}

async fn falls_back_rather_than_fails(value: &str) -> laravel::Result<()> {
    set_config(&[(PRODUCTS_PER_PAGE, json!(value))]).await?;

    assert_eq!(toolbar::available_limits().await?, DEFAULT_LIMITS.to_vec());
    assert_eq!(toolbar::default_limit().await?, 12);
    Ok(())
}

#[laravel::test]
async fn should_fall_back_rather_than_fail_when_the_configured_value_is_unusable__ten_twenty(
    _app: Application,
) -> laravel::Result<()> {
    falls_back_rather_than_fails("ten, twenty").await
}

#[laravel::test]
async fn should_fall_back_rather_than_fail_when_the_configured_value_is_unusable__0(
    _app: Application,
) -> laravel::Result<()> {
    falls_back_rather_than_fails("0").await
}

#[laravel::test]
async fn should_fall_back_rather_than_fail_when_the_configured_value_is_unusable__empty(
    _app: Application,
) -> laravel::Result<()> {
    falls_back_rather_than_fails(" , ").await
}

#[laravel::test]
async fn should_fall_back_rather_than_fail_when_the_configured_value_is_unusable__abc(
    _app: Application,
) -> laravel::Result<()> {
    falls_back_rather_than_fails("abc").await
}

#[laravel::test]
async fn should_keep_only_the_usable_page_sizes_from_a_partly_broken_value(_app: Application) -> laravel::Result<()> {
    set_config(&[(PRODUCTS_PER_PAGE, json!("ten, 20, 0, 40"))]).await?;

    assert_eq!(toolbar::available_limits().await?, vec![20, 40]);
    Ok(())
}

#[laravel::test]
async fn should_read_a_configured_list_as_whole_numbers_spaces_and_repeats_aside(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[(PRODUCTS_PER_PAGE, json!(" 10, 20 , 20, 30 "))]).await?;

    assert_eq!(toolbar::available_limits().await?, vec![10, 20, 30]);
    assert_eq!(toolbar::default_limit().await?, 10);
    Ok(())
}
