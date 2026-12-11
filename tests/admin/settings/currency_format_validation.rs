//! Port of `packages/Webkul/Admin/tests/Feature/Settings/CurrencyFormatValidationTest.php`.

use app::models::core::Currency;
use app::product::types::offer_lines;
use app::support::core;
use laravel::model::update;
use laravel::str::random;
use laravel::testing::prelude::*;

use crate::support::product::create_simple_product;
use crate::support::{admin_session, login_as_admin, route};

// Validation

#[laravel::test]
async fn should_refuse_a_currency_symbol_carrying_markup_when_a_currency_is_created(
    app: Application,
) -> laravel::Result<()> {
    let name = format!("Testing {}", random(10));

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.currencies.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "code": random(3).to_uppercase(),
            "name": name,
            "symbol": "<img src=x onerror=alert(1)>",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["symbol"]);

    app.assert_database_missing("currencies", json!({ "name": name })).await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_currency_format_that_is_not_one_the_storefront_can_render_when_a_currency_is_updated(
    app: Application,
) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.currencies.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": currency.id,
            "name": "Testing",
            "symbol": "\"><script>alert(1)</script>",
            "decimal": "two",
            "group_separator": "<b>",
            "decimal_separator": "<i>",
            "currency_position": "middle",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[
            "symbol",
            "decimal",
            "group_separator",
            "decimal_separator",
            "currency_position",
        ]);

    app.assert_database_has(
        "currencies",
        json!({
            "id": currency.id,
            "name": currency.name,
            "group_separator": currency.group_separator,
            "currency_position": currency.currency_position,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_keep_accepting_an_ordinary_currency_format(app: Application) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let admin = login_as_admin().await?;

    // `CurrencyPositionEnum::RIGHT_WITH_SPACE->value`.
    let right_with_space = "right_with_space";

    app.put(route("admin.settings.currencies.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": currency.id,
            "name": "Swiss Franc",
            "symbol": "CHF",
            "decimal": 2,
            "group_separator": "'",
            "decimal_separator": ".",
            "currency_position": right_with_space,
        }))
        .await
        .assert_ok();

    app.assert_database_has(
        "currencies",
        json!({
            "id": currency.id,
            "name": "Swiss Franc",
            "symbol": "CHF",
            "group_separator": "'",
            "decimal_separator": ".",
            "currency_position": right_with_space,
        }),
    )
    .await;
    Ok(())
}

// Storefront

#[laravel::test]
async fn should_escape_the_currency_symbol_in_a_customer_group_price_offer_line(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    // The PHP test sets the symbol and position on `core()->getCurrentCurrency()` in memory; the
    // Rust core holds the currencies it loaded, so the current currency is changed where core
    // reads it from and core reloaded.
    let current = core::load()
        .await?
        .current_currency()
        .map(|currency| currency.id)
        .expect("the store has a current currency");

    let mut currency = Currency::find_or_fail(current).await?;

    update!(currency {
        symbol: Some("<img src=x onerror=alert(1)>".to_owned()),
        // `CurrencyPositionEnum::LEFT->value`.
        currency_position: Some("left".to_owned()),
    })
    .await?;

    core::refresh().await?;

    let lines = offer_lines(&product, 2).await?;

    assert!(!lines.contains("<img"), "the offer line carries markup: {lines}");
    assert!(
        lines.contains("&lt;img src=x onerror=alert(1)&gt;"),
        "the offer line doesn't carry the escaped symbol: {lines}"
    );
    Ok(())
}
