//! Port of `Core/tests/Unit/Rules/StateBelongsToCountryTest.php`.

use app::support::core::rules::StateBelongsToCountry;
use laravel::testing::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::{Map, Value, json};

/// Whether the given state passes the rule for the given country.
async fn state_belongs_to_country(country: Value, state: Value) -> bool {
    let mut input = Map::new();
    input.insert("state".to_owned(), state);

    Rules::new()
        .field("state", [Rule::custom(StateBelongsToCountry::new(country))])
        .validate(&input)
        .await
        .is_ok()
}

// ============================================================================
// State Codes
// ============================================================================

#[laravel::test]
async fn should_accept_a_state_code_the_country_has(_app: Application) {
    assert!(state_belongs_to_country(json!("US"), json!("CA")).await);
}

#[laravel::test]
async fn should_match_the_state_code_without_regard_to_case_or_surrounding_spaces__dataset_lower_case(
    _app: Application,
) {
    assert!(state_belongs_to_country(json!("us"), json!("ca")).await);
}

#[laravel::test]
async fn should_match_the_state_code_without_regard_to_case_or_surrounding_spaces__dataset_padded(_app: Application) {
    assert!(state_belongs_to_country(json!("us"), json!(" CA ")).await);
}

#[laravel::test]
async fn should_reject_a_state_code_belonging_to_another_country(_app: Application) {
    assert!(!state_belongs_to_country(json!("IN"), json!("CA")).await);
}

#[laravel::test]
async fn should_reject_a_state_code_the_country_does_not_have(_app: Application) {
    assert!(!state_belongs_to_country(json!("IN"), json!("XX")).await);
}

// ============================================================================
// Unusual Input
// ============================================================================

#[laravel::test]
async fn should_accept_any_state_for_a_country_without_a_state_list(_app: Application) {
    assert!(state_belongs_to_country(json!("GB"), json!("Greater London")).await);
}

#[laravel::test]
async fn should_leave_a_blank_country_or_a_blank_state_alone__dataset_blank_country(_app: Application) {
    assert!(state_belongs_to_country(json!(""), json!("CA")).await);
}

#[laravel::test]
async fn should_leave_a_blank_country_or_a_blank_state_alone__dataset_null_country(_app: Application) {
    assert!(state_belongs_to_country(Value::Null, json!("CA")).await);
}

#[laravel::test]
async fn should_leave_a_blank_country_or_a_blank_state_alone__dataset_blank_state(_app: Application) {
    assert!(state_belongs_to_country(json!("US"), json!("")).await);
}

#[laravel::test]
async fn should_leave_a_blank_country_or_a_blank_state_alone__dataset_null_state(_app: Application) {
    assert!(state_belongs_to_country(json!("US"), Value::Null).await);
}

#[laravel::test]
async fn should_reject_a_state_that_is_not_a_string_for_a_country_with_a_state_list(_app: Application) {
    assert!(!state_belongs_to_country(json!("US"), json!(["CA"])).await);
}
