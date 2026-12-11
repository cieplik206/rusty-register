//! Port of `packages/Webkul/Tax/tests/Unit/TaxTest.php`.
//!
//! The `(object)` carts the totals tests hand the facade are JSON objects, and
//! `config(['app.default_country' => 'de'])` is the application's `APP_DEFAULT_COUNTRY`.

use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use app::tax::{self, TaxAddress, TaxBreakdown, TaxBreakdownItem};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{merge, set_config};

/// `taxCategoryWithRates($rates)`: a tax category mapped to one rate per entry, each a
/// country-wide rate for the US unless overridden.
async fn tax_category_with_rates(rates: &[Value]) -> laravel::Result<TaxCategory> {
    let tax_category = TaxCategory::factory().create().await?;

    for rate in rates {
        let rate = merge(json!({ "country": "US", "state": "", "zip_code": "*" }), rate.clone());

        let tax_rate = create!(TaxRate::factory() {
            country: rate["country"].as_str().unwrap_or_default().to_owned(),
            state: rate["state"].as_str().unwrap_or_default().to_owned(),
            zip_code: rate["zip_code"].as_str().map(str::to_owned),
            is_zip: rate["is_zip"].as_i64().is_some_and(|is_zip| is_zip == 1),
            zip_from: rate["zip_from"].as_str().map(str::to_owned),
            zip_to: rate["zip_to"].as_str().map(str::to_owned),
            tax_rate: crate::support::product::decimal(rate["tax_rate"].as_f64().unwrap_or_default()),
        })
        .await?;

        create!(TaxMap::factory() {
            tax_category_id: tax_category.id,
            tax_rate_id: tax_rate.id,
        })
        .await?;
    }

    Ok(tax_category)
}

/// `applicableRate($taxCategory, $address)`: the rate the tax category applies to the address, or
/// `None` when none applies.
async fn applicable_rate(tax_category: &TaxCategory, address: &TaxAddress) -> laravel::Result<Option<TaxRate>> {
    let mut applied = None;

    tax::is_tax_applicable_in_current_address(tax_category, address, |rate| {
        applied = Some(rate);
    })
    .await?;

    Ok(applied)
}

/// `['country' => ..., 'state' => ..., 'postcode' => ...]`.
fn address(country: Option<&str>, state: &str, postcode: &str) -> TaxAddress {
    TaxAddress {
        country: country.map(str::to_owned),
        state: Some(state.to_owned()),
        postcode: Some(postcode.to_owned()),
    }
}

/// `->tax_rate->toEqual($rate)`.
fn assert_rate(rate: Option<TaxRate>, expected: f64) {
    let rate = rate.expect("a rate applies");

    assert_eq!(rate.tax_rate.to_f64(), Some(expected));
}

/// `it('should break the tax down per item on the discounted amount when tax follows the discount')`.
async fn assert_tax_breakdown(apply_tax_on: &str, taxable_amount: f64) -> laravel::Result<()> {
    set_config(&[
        ("sales.taxes.calculation.product_prices", json!("excluding_tax")),
        ("sales.taxes.calculation.apply_tax_on", json!(apply_tax_on)),
    ])
    .await?;

    let cart = json!({
        "items": [
            {
                "name": "Running Shoe",
                "applied_tax_rate": "VAT",
                "tax_percent": 10,
                "total": 100,
                "base_total": 100,
                "discount_amount": 10,
                "base_discount_amount": 10,
                "tax_amount": 9,
                "base_tax_amount": 9,
            },
        ],
        "selected_shipping_rate": null,
    });

    assert_eq!(
        tax::get_tax_breakdown(&cart, false).await?,
        vec![(
            "VAT (10%)".to_owned(),
            TaxBreakdown {
                tax_amount: 9.0,
                items: vec![TaxBreakdownItem {
                    name: "Running Shoe".to_owned(),
                    tax_amount: 9.0,
                    taxable_amount,
                }],
            },
        )]
    );

    Ok(())
}

/// An application whose `app.default_country` is `de`.
fn app_with_default_country_de() -> Application {
    app::testing::configure()
        .with_envs([("APP_DEFAULT_COUNTRY", "de")])
        .create()
}

// Rate Matching

#[laravel::test]
async fn should_apply_a_country_wide_rate_anywhere_in_the_country(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({ "tax_rate": 10 })]).await?;

    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "CA", "90001")).await?,
        10.0,
    );

    Ok(())
}

#[laravel::test]
async fn should_apply_nothing_in_another_country(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({ "tax_rate": 10 })]).await?;

    assert!(
        applicable_rate(&tax_category, &address(Some("IN"), "DL", "110001"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_apply_nothing_to_an_address_without_a_country(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({ "tax_rate": 10 })]).await?;

    assert!(
        applicable_rate(&tax_category, &address(None, "CA", "90001"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_prefer_the_rate_of_the_state_over_the_country_wide_one(_app: Application) -> laravel::Result<()> {
    let tax_category =
        tax_category_with_rates(&[json!({ "tax_rate": 5 }), json!({ "tax_rate": 18, "state": "CA" })]).await?;

    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "CA", "90001")).await?,
        18.0,
    );
    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "NY", "10001")).await?,
        5.0,
    );

    Ok(())
}

#[laravel::test]
async fn should_match_a_rate_pinned_to_one_zip_code_only_at_that_zip_code(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({ "tax_rate": 7, "zip_code": "90001" })]).await?;

    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "CA", "90001")).await?,
        7.0,
    );
    assert!(
        applicable_rate(&tax_category, &address(Some("US"), "CA", "90002"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_match_a_rate_pinned_to_a_zip_code_range_inside_that_range(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({
        "tax_rate": 7,
        "is_zip": 1,
        "zip_code": null,
        "zip_from": "10000",
        "zip_to": "20000",
    })])
    .await?;

    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "NY", "15000")).await?,
        7.0,
    );
    assert!(
        applicable_rate(&tax_category, &address(Some("US"), "NY", "9000"))
            .await?
            .is_none()
    );
    assert!(
        applicable_rate(&tax_category, &address(Some("US"), "NY", "20001"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn should_take_the_highest_rate_when_several_rates_apply(_app: Application) -> laravel::Result<()> {
    let tax_category = tax_category_with_rates(&[json!({ "tax_rate": 5 }), json!({ "tax_rate": 12 })]).await?;

    assert_rate(
        applicable_rate(&tax_category, &address(Some("US"), "CA", "90001")).await?,
        12.0,
    );

    Ok(())
}

// Totals

#[laravel::test]
async fn should_sum_the_tax_of_the_items_and_the_shipping_by_rate(_app: Application) -> laravel::Result<()> {
    let cart = json!({
        "items": [
            { "applied_tax_rate": "VAT", "tax_percent": 18, "tax_amount": 1.804, "base_tax_amount": 1.804 },
            { "applied_tax_rate": "VAT", "tax_percent": 18, "tax_amount": 1.802, "base_tax_amount": 1.802 },
            { "applied_tax_rate": "GST", "tax_percent": 5, "tax_amount": 0.5, "base_tax_amount": 0.5 },
        ],
        "selected_shipping_rate": {
            "applied_tax_rate": "VAT",
            "tax_percent": 18,
            "tax_amount": 0.9,
            "base_tax_amount": 0.9,
        },
    });

    assert_eq!(
        tax::get_tax_rates_with_amount(&cart, false).await?,
        vec![("VAT (18%)".to_owned(), 4.51), ("GST (5%)".to_owned(), 0.5)]
    );

    Ok(())
}

#[laravel::test]
async fn should_leave_untaxed_shipping_out_of_the_tax_summary(_app: Application) -> laravel::Result<()> {
    let cart = json!({
        "items": [
            { "applied_tax_rate": "VAT", "tax_percent": 18, "tax_amount": 1.8, "base_tax_amount": 1.8 },
        ],
        "selected_shipping_rate": {
            "applied_tax_rate": null,
            "tax_percent": 0,
            "tax_amount": 0,
            "base_tax_amount": 0,
        },
    });

    assert_eq!(
        tax::get_tax_rates_with_amount(&cart, false).await?,
        vec![("VAT (18%)".to_owned(), 1.8)]
    );

    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_break_the_tax_down_per_item_on_the_discounted_amount_when_tax_follows_the_discount__dataset_after_the_discount(
    _app: Application,
) -> laravel::Result<()> {
    assert_tax_breakdown("after_discount", 90.0).await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_break_the_tax_down_per_item_on_the_discounted_amount_when_tax_follows_the_discount__dataset_before_the_discount(
    _app: Application,
) -> laravel::Result<()> {
    assert_tax_breakdown("before_discount", 100.0).await
}

// Settings

#[laravel::test]
async fn should_know_whether_product_and_shipping_prices_include_tax(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.taxes.calculation.product_prices", json!("including_tax")),
        ("sales.taxes.calculation.shipping_prices", json!("excluding_tax")),
    ])
    .await?;

    assert!(tax::is_inclusive_tax_product_prices().await?);
    assert!(!tax::is_inclusive_tax_shipping_prices().await?);

    Ok(())
}

#[laravel::test]
async fn should_read_the_default_destination_from_the_settings(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.taxes.default_destination_calculation.country", json!("IN")),
        ("sales.taxes.default_destination_calculation.state", json!("DL")),
        ("sales.taxes.default_destination_calculation.post_code", json!("110001")),
    ])
    .await?;

    let address = tax::get_default_address().await?;

    assert_eq!(address.country.as_deref(), Some("IN"));
    assert_eq!(address.state.as_deref(), Some("DL"));
    assert_eq!(address.postcode.as_deref(), Some("110001"));

    Ok(())
}

#[laravel::test(app = app_with_default_country_de)]
async fn should_fall_back_to_the_application_country_when_no_default_destination_is_set(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[("sales.taxes.default_destination_calculation.country", json!(""))]).await?;

    assert_eq!(tax::get_default_address().await?.country.as_deref(), Some("DE"));

    Ok(())
}

#[laravel::test]
async fn should_read_the_shipping_origin_from_the_settings(_app: Application) -> laravel::Result<()> {
    set_config(&[
        ("sales.shipping.origin.country", json!("US")),
        ("sales.shipping.origin.state", json!("CA")),
        ("sales.shipping.origin.zipcode", json!("90001")),
    ])
    .await?;

    let address = tax::get_shipping_origin_address().await?;

    assert_eq!(address.country.as_deref(), Some("US"));
    assert_eq!(address.state.as_deref(), Some("CA"));
    assert_eq!(address.postcode.as_deref(), Some("90001"));

    Ok(())
}
