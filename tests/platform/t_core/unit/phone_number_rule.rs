//! Port of `Core/tests/Unit/PhoneNumberRuleTest.php`.

use app::support::core::rules::PhoneNumber;
use laravel::testing::prelude::*;
use laravel::validation::{Rule, Rules};
use serde_json::{Map, Value};

/// Whether the rule accepts the given number.
async fn phone_number_passes(value: &str) -> bool {
    let mut input = Map::new();
    input.insert("phone".to_owned(), Value::String(value.to_owned()));

    Rules::new()
        .field("phone", [Rule::custom(PhoneNumber)])
        .validate(&input)
        .await
        .is_ok()
}

macro_rules! phone_number_tests {
    ($($test:ident: $value:literal => $passes:literal,)*) => {$(
        #[laravel::test]
        async fn $test(_app: Application) {
            assert_eq!(phone_number_passes($value).await, $passes);
        }
    )*};
}

// ============================================================================
// Accepted Numbers
// ============================================================================

phone_number_tests! {
    should_accept_a_phone_number_written_with_separators__0412_345_678: "0412 345 678" => true,
    should_accept_a_phone_number_written_with_separators__555_123_4567: "(555) 123-4567" => true,
    should_accept_a_phone_number_written_with_separators__44_20_7946_0958: "+44 20 7946 0958" => true,
    should_accept_a_phone_number_written_with_separators__06_12_34_56_78: "06.12.34.56.78" => true,
    should_accept_a_phone_number_written_with_separators__1_800_555_0199: "+1-800-555-0199" => true,
    should_accept_a_phone_number_written_with_separators__49_0_30_901820: "+49 (0) 30 901820" => true,
}

phone_number_tests! {
    should_accept_a_phone_number_written_as_bare_digits__9876543210: "9876543210" => true,
    should_accept_a_phone_number_written_as_bare_digits__919876543210: "+919876543210" => true,
}

// ============================================================================
// Rejected Values
// ============================================================================

phone_number_tests! {
    should_reject_a_value_that_is_not_a_phone_number__abc: "abc" => false,
    should_reject_a_value_that_is_not_a_phone_number__call_me: "call me" => false,
    should_reject_a_value_that_is_not_a_phone_number__12a34: "12a34" => false,
    should_reject_a_value_that_is_not_a_phone_number__555_ext: "555 ext" => false,
    should_reject_a_value_that_is_not_a_phone_number__empty: "+" => false,
    should_reject_a_value_that_is_not_a_phone_number__empty_2: "()" => false,
    should_reject_a_value_that_is_not_a_phone_number__empty_3: "---" => false,
    should_reject_a_value_that_is_not_a_phone_number__5: "+-5" => false,
}
