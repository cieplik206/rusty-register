//! Port of `Core/tests/Unit/Rules/CoreRulesTest.php`.

use app::support::core::rules::{
    Address, AddressLines, Code, CommaSeparatedInteger, Decimal, PhoneNumber, PostCode, Regex, Slug,
};
use laravel::testing::prelude::*;
use laravel::validation::{Rule, Rules, ValidationRule};
use serde_json::{Map, Value, json};

/// Whether the given value passes the given rule.
async fn passes_rule(rule: impl ValidationRule + 'static, value: Value) -> bool {
    let mut input = Map::new();
    input.insert("value".to_owned(), value);

    Rules::new()
        .field("value", [Rule::custom(rule)])
        .validate(&input)
        .await
        .is_ok()
}

// ============================================================================
// Code
// ============================================================================

#[laravel::test]
async fn should_accept_a_well_formed_code__dataset_letters_only(_app: Application) {
    let value = json!("color");

    assert!(passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_well_formed_code__dataset_letters_and_digits(_app: Application) {
    let value = json!("size2");

    assert!(passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_well_formed_code__dataset_letters_and_underscores(_app: Application) {
    let value = json!("shoe_size");

    assert!(passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_malformed_code__dataset_starting_with_a_digit(_app: Application) {
    let value = json!("2size");

    assert!(!passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_malformed_code__dataset_starting_with_an_underscore(_app: Application) {
    let value = json!("_size");

    assert!(!passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_malformed_code__dataset_with_a_hyphen(_app: Application) {
    let value = json!("shoe-size");

    assert!(!passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_malformed_code__dataset_with_a_space(_app: Application) {
    let value = json!("shoe size");

    assert!(!passes_rule(Code, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_malformed_code__dataset_a_single_letter(_app: Application) {
    let value = json!("a");

    assert!(!passes_rule(Code, value.clone()).await);
}

// ============================================================================
// Decimal
// ============================================================================

#[laravel::test]
async fn should_accept_a_decimal_with_up_to_four_decimal_places__dataset_an_integer(_app: Application) {
    let value = json!("10");

    assert!(passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_decimal_with_up_to_four_decimal_places__dataset_one_decimal_place(_app: Application) {
    let value = json!("10.5");

    assert!(passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_decimal_with_up_to_four_decimal_places__dataset_four_decimal_places(_app: Application) {
    let value = json!("10.1234");

    assert!(passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_decimal__dataset_five_decimal_places(_app: Application) {
    let value = json!("10.12345");

    assert!(!passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_decimal__dataset_a_comma_separator(_app: Application) {
    let value = json!("10,5");

    assert!(!passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_decimal__dataset_letters(_app: Application) {
    let value = json!("ten");

    assert!(!passes_rule(Decimal, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_decimal__dataset_a_negative_sign(_app: Application) {
    let value = json!("-10");

    assert!(!passes_rule(Decimal, value.clone()).await);
}

// ============================================================================
// Phone Number
// ============================================================================

#[laravel::test]
async fn should_accept_a_phone_number_made_of_digits_with_an_optional_leading_plus__dataset_digits_only(
    _app: Application,
) {
    let value = json!("9876543210");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_made_of_digits_with_an_optional_leading_plus__dataset_leading_plus(
    _app: Application,
) {
    let value = json!("+919876543210");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_written_with_the_separators_people_use__dataset_spaces(_app: Application) {
    let value = json!("0412 345 678");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_written_with_the_separators_people_use__dataset_hyphens(_app: Application) {
    let value = json!("+1-800-555-0199");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_written_with_the_separators_people_use__dataset_parentheses(_app: Application) {
    let value = json!("(555) 123-4567");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_written_with_the_separators_people_use__dataset_dots(_app: Application) {
    let value = json!("06.12.34.56.78");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_phone_number_written_with_the_separators_people_use__dataset_a_country_code_and_brackets(
    _app: Application,
) {
    let value = json!("+49 (0) 30 901820");

    assert!(passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_phone_number__dataset_letters(_app: Application) {
    let value = json!("CALL-ME");

    assert!(!passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_phone_number__dataset_a_plus_in_the_middle(_app: Application) {
    let value = json!("98+76543210");

    assert!(!passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_phone_number__dataset_separators_alone(_app: Application) {
    let value = json!("--- ()");

    assert!(!passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_phone_number__dataset_a_leading_separator(_app: Application) {
    let value = json!("+-5");

    assert!(!passes_rule(PhoneNumber, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_value_that_is_not_a_phone_number__dataset_a_trailing_word(_app: Application) {
    let value = json!("555 ext");

    assert!(!passes_rule(PhoneNumber, value.clone()).await);
}

// ============================================================================
// Post Code
// ============================================================================

#[laravel::test]
async fn should_accept_a_post_code_of_letters_and_digits_with_spaces_or_hyphens_inside__dataset_digits(
    _app: Application,
) {
    let value = json!("110001");

    assert!(passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_post_code_of_letters_and_digits_with_spaces_or_hyphens_inside__dataset_letters_and_digits(
    _app: Application,
) {
    let value = json!("SW1A1AA");

    assert!(passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_post_code_of_letters_and_digits_with_spaces_or_hyphens_inside__dataset_inner_space(
    _app: Application,
) {
    let value = json!("SW1A 1AA");

    assert!(passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_post_code_of_letters_and_digits_with_spaces_or_hyphens_inside__dataset_inner_hyphen(
    _app: Application,
) {
    let value = json!("12345-6789");

    assert!(passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_post_code_that_starts_or_ends_with_a_separator_or_holds_other_characters__dataset_leading_space(
    _app: Application,
) {
    let value = json!(" 110001");

    assert!(!passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_post_code_that_starts_or_ends_with_a_separator_or_holds_other_characters__dataset_trailing_hyphen(
    _app: Application,
) {
    let value = json!("110001-");

    assert!(!passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_post_code_that_starts_or_ends_with_a_separator_or_holds_other_characters__dataset_a_dot(
    _app: Application,
) {
    let value = json!("110.001");

    assert!(!passes_rule(PostCode, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_post_code_that_starts_or_ends_with_a_separator_or_holds_other_characters__dataset_a_single_character(
    _app: Application,
) {
    let value = json!("1");

    assert!(!passes_rule(PostCode, value.clone()).await);
}

// ============================================================================
// Slug
// ============================================================================

#[laravel::test]
async fn should_accept_a_slug_of_unicode_letters_and_digits_joined_by_single_hyphens__dataset_ascii_words(
    _app: Application,
) {
    let value = json!("running-shoes");

    assert!(passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_slug_of_unicode_letters_and_digits_joined_by_single_hyphens__dataset_digits(
    _app: Application,
) {
    let value = json!("shoes-2026");

    assert!(passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_slug_of_unicode_letters_and_digits_joined_by_single_hyphens__dataset_accented_letters(
    _app: Application,
) {
    let value = json!("chaussures-été");

    assert!(passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_slug_of_unicode_letters_and_digits_joined_by_single_hyphens__dataset_devanagari_letters(
    _app: Application,
) {
    let value = json!("जूते");

    assert!(passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_leading_hyphen(
    _app: Application,
) {
    let value = json!("-shoes");

    assert!(!passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_trailing_hyphen(
    _app: Application,
) {
    let value = json!("shoes-");

    assert!(!passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_double_hyphen(
    _app: Application,
) {
    let value = json!("running--shoes");

    assert!(!passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_a_space(
    _app: Application,
) {
    let value = json!("running shoes");

    assert!(!passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_an_underscore(
    _app: Application,
) {
    let value = json!("running_shoes");

    assert!(!passes_rule(Slug, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_slug_with_a_separator_in_the_wrong_place_or_an_unsupported_character__dataset_a_slash(
    _app: Application,
) {
    let value = json!("running/shoes");

    assert!(!passes_rule(Slug, value.clone()).await);
}

// ============================================================================
// Address
// ============================================================================

#[laravel::test]
async fn should_accept_a_street_address_in_any_supported_script__dataset_latin(_app: Application) {
    let value = json!("221B Baker Street, Marylebone");

    assert!(passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_street_address_in_any_supported_script__dataset_with_parentheses(_app: Application) {
    let value = json!("Flat 4 (rear entrance)");

    assert!(passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_street_address_in_any_supported_script__dataset_devanagari(_app: Application) {
    let value = json!("नई दिल्ली 110001");

    assert!(passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_street_address_in_any_supported_script__dataset_arabic(_app: Application) {
    let value = json!("شارع الملك فهد");

    assert!(passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_street_address_in_any_supported_script__dataset_han(_app: Application) {
    let value = json!("北京市朝阳区");

    assert!(passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_street_address_that_is_too_long_or_holds_unsupported_characters__dataset_sixty_one_characters(
    _app: Application,
) {
    let value = json!("a".repeat(61));

    assert!(!passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_street_address_that_is_too_long_or_holds_unsupported_characters__dataset_an_at_sign(
    _app: Application,
) {
    let value = json!("Baker Street @ Marylebone");

    assert!(!passes_rule(Address, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_street_address_that_is_too_long_or_holds_unsupported_characters__dataset_angle_brackets(
    _app: Application,
) {
    let value = json!("<script>alert(1)</script>");

    assert!(!passes_rule(Address, value.clone()).await);
}

// ============================================================================
// Address Lines
// ============================================================================

#[laravel::test]
async fn should_accept_street_lines_that_fit_the_address_column_once_joined__dataset_one_short_line(_app: Application) {
    let value = json!(["221B Baker Street"]);

    assert!(passes_rule(AddressLines, value.clone()).await);
}

#[laravel::test]
async fn should_accept_street_lines_that_fit_the_address_column_once_joined__dataset_two_lines_filling_the_column(
    _app: Application,
) {
    let value = json!(["a".repeat(200), "b".repeat(54)]);

    assert!(passes_rule(AddressLines, value.clone()).await);
}

#[laravel::test]
async fn should_accept_street_lines_that_fit_the_address_column_once_joined__dataset_multibyte_characters_counted_as_characters(
    _app: Application,
) {
    let value = json!(["न".repeat(255)]);

    assert!(passes_rule(AddressLines, value.clone()).await);
}

#[laravel::test]
async fn should_reject_street_lines_that_run_past_the_address_column_once_joined__dataset_one_over_long_line(
    _app: Application,
) {
    let value = json!(["a".repeat(256)]);

    assert!(!passes_rule(AddressLines, value.clone()).await);
}

#[laravel::test]
async fn should_reject_street_lines_that_run_past_the_address_column_once_joined__dataset_two_lines_that_each_fit_alone(
    _app: Application,
) {
    let value = json!(["a".repeat(200), "b".repeat(55)]);

    assert!(!passes_rule(AddressLines, value.clone()).await);
}

// ============================================================================
// Comma Separated Integer
// ============================================================================

#[laravel::test]
async fn should_accept_a_comma_separated_list_of_integers__dataset_a_single_integer(_app: Application) {
    let value = json!("12");

    assert!(passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_comma_separated_list_of_integers__dataset_a_list(_app: Application) {
    let value = json!("12,24,36");

    assert!(passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_accept_a_comma_separated_list_of_integers__dataset_a_list_with_spaces_after_the_commas(
    _app: Application,
) {
    let value = json!("12, 24, 36");

    assert!(passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_comma_separated_list_holding_anything_but_integers__dataset_a_decimal(_app: Application) {
    let value = json!("12,24.5");

    assert!(!passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_comma_separated_list_holding_anything_but_integers__dataset_a_word(_app: Application) {
    let value = json!("12,twenty-four");

    assert!(!passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_comma_separated_list_holding_anything_but_integers__dataset_a_trailing_comma(
    _app: Application,
) {
    let value = json!("12,24,");

    assert!(!passes_rule(CommaSeparatedInteger, value.clone()).await);
}

#[laravel::test]
async fn should_reject_a_comma_separated_list_holding_anything_but_integers__dataset_a_negative_integer(
    _app: Application,
) {
    let value = json!("12,-24");

    assert!(!passes_rule(CommaSeparatedInteger, value.clone()).await);
}

// ============================================================================
// Regex
// ============================================================================

#[laravel::test]
async fn should_accept_a_regular_expression_both_the_server_and_the_browser_can_compile__dataset_no_modifiers(
    _app: Application,
) {
    let value = json!("/^[a-z]+$/");

    assert!(passes_rule(Regex, value.clone()).await);
    assert!(Regex::is_usable(&value));
}

#[laravel::test]
async fn should_accept_a_regular_expression_both_the_server_and_the_browser_can_compile__dataset_shared_modifiers(
    _app: Application,
) {
    let value = json!("/^[a-z]+$/imsu");

    assert!(passes_rule(Regex, value.clone()).await);
    assert!(Regex::is_usable(&value));
}

#[laravel::test]
async fn should_reject_a_regular_expression_the_browser_could_not_compile__dataset_a_hash_delimiter(_app: Application) {
    let value = json!("#^[a-z]+$#");

    assert!(!passes_rule(Regex, value.clone()).await);
    assert!(!Regex::is_usable(&value));
}

#[laravel::test]
async fn should_reject_a_regular_expression_the_browser_could_not_compile__dataset_no_delimiters(_app: Application) {
    let value = json!("^[a-z]+$");

    assert!(!passes_rule(Regex, value.clone()).await);
    assert!(!Regex::is_usable(&value));
}

#[laravel::test]
async fn should_reject_a_regular_expression_the_browser_could_not_compile__dataset_a_pcre_only_modifier(
    _app: Application,
) {
    let value = json!("/^[a-z]+$/x");

    assert!(!passes_rule(Regex, value.clone()).await);
    assert!(!Regex::is_usable(&value));
}

#[laravel::test]
async fn should_reject_a_regular_expression_the_browser_could_not_compile__dataset_an_unbalanced_group(
    _app: Application,
) {
    let value = json!("/^([a-z]+$/");

    assert!(!passes_rule(Regex, value.clone()).await);
    assert!(!Regex::is_usable(&value));
}

#[laravel::test]
async fn should_reject_a_regular_expression_the_browser_could_not_compile__dataset_not_a_string(_app: Application) {
    let value = json!(["/a/"]);

    assert!(!passes_rule(Regex, value.clone()).await);
    assert!(!Regex::is_usable(&value));
}
