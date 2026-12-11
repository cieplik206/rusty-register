//! Port of `Core/tests/Unit/DependsConditionTest.php`.

use app::support::core::depends_condition::DependsCondition;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

// ============================================================================
// Reading The Condition
// ============================================================================

#[laravel::test]
async fn should_permit_a_field_that_declares_no_condition(_app: Application) {
    assert!(DependsCondition::new(None).permits(true, Some(&json!("0"))));
    assert!(DependsCondition::new(Some("")).permits(true, Some(&json!("0"))));
}

#[laravel::test]
async fn should_permit_a_field_whose_sibling_the_save_does_not_carry(_app: Application) {
    assert!(DependsCondition::new(Some("enabled:1")).permits(false, None));
}

#[laravel::test]
async fn should_name_the_sibling_field_the_condition_reads(_app: Application) {
    assert_eq!(
        DependsCondition::new(Some("auth_type:api_key,cloud_api_key")).field_name(),
        "auth_type"
    );
}

// ============================================================================
// Matching A Value
// ============================================================================

fn matches_a_boolean_condition(condition: &str, value: Value, met: bool) {
    assert_eq!(DependsCondition::new(Some(condition)).permits(true, Some(&value)), met);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_on_written_as_1(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:1", json!("1"), true);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_off_written_as_1(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:1", json!("0"), false);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_on_written_as_true(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:true", json!("1"), true);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_off_written_as_true(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:true", json!("0"), false);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_on_written_as_0(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:0", json!("0"), true);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_off_written_as_0(
    _app: Application,
) {
    matches_a_boolean_condition("enabled:0", json!("1"), false);
}

#[laravel::test]
async fn should_match_a_boolean_condition_against_what_the_form_posts_for_it__dataset_integer_value(_app: Application) {
    matches_a_boolean_condition("enabled:1", json!(1), true);
}

fn matches_a_select_condition(value: Value, met: bool) {
    assert_eq!(
        DependsCondition::new(Some("auth_type:api_key,cloud_api_key")).permits(true, Some(&value)),
        met
    );
}

#[laravel::test]
async fn should_match_a_select_condition_against_one_of_the_values_it_lists__dataset_first_listed(_app: Application) {
    matches_a_select_condition(json!("api_key"), true);
}

#[laravel::test]
async fn should_match_a_select_condition_against_one_of_the_values_it_lists__dataset_second_listed(_app: Application) {
    matches_a_select_condition(json!("cloud_api_key"), true);
}

#[laravel::test]
async fn should_match_a_select_condition_against_one_of_the_values_it_lists__dataset_not_listed(_app: Application) {
    matches_a_select_condition(json!("basic"), false);
}

#[laravel::test]
async fn should_match_a_select_condition_against_one_of_the_values_it_lists__dataset_blank(_app: Application) {
    matches_a_select_condition(json!(""), false);
}
