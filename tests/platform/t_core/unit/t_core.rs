//! Port of `Core/tests/Unit/CoreTest.php`.
//!
//! `core()` is the request's snapshot of channels, locales and currencies: a test loads it once
//! its fixtures exist (`core::load`), and reloads it after writing more (`core::refresh`).
//! `CurrencyPositionEnum` values are the `currency_position` column's strings.

use app::config::bagisto::Bagisto;
use app::models::core::{Channel, Currency, CurrencyExchangeRate, Locale};
use app::support::core;
use app::support::translator;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

use crate::support::assert_price;

/// The `currency positions` dataset: `CurrencyPositionEnum` case => `sprintf` pattern.
const LEFT: (&str, &str) = ("left", "%1$s%2$s");
const LEFT_WITH_SPACE: (&str, &str) = ("left_with_space", "%1$s %2$s");
const RIGHT: (&str, &str) = ("right", "%2$s%1$s");
const RIGHT_WITH_SPACE: (&str, &str) = ("right_with_space", "%2$s %1$s");

/// `sprintf($pattern, $symbol, $amount)` for the dataset's positional patterns.
fn sprintf(pattern: &str, symbol: &str, amount: &str) -> String {
    pattern.replace("%1$s", symbol).replace("%2$s", amount)
}

/// Create a currency with the given symbol and position, and a channel that uses it as its base
/// currency, and make that channel the current one.
async fn currency_of_new_current_channel(
    symbol: Option<&str>,
    position: Option<&str>,
    code: Option<&str>,
) -> laravel::Result<Currency> {
    let symbol = symbol.map(str::to_owned);
    let position = position.map(str::to_owned);

    let currency = match code {
        Some(code) => {
            create!(Currency::factory() {
                code: code,
                symbol: symbol,
                currency_position: position,
            })
            .await?
        }
        None => {
            create!(Currency::factory() {
                symbol: symbol,
                currency_position: position,
            })
            .await?
        }
    };

    let channel = create!(Channel::factory() { base_currency_id: currency.id }).await?;

    channel.currencies().sync([currency.id]).await?;

    core::refresh().await?.set_current_channel(channel.id);

    Ok(currency)
}

/// `request()->merge($input)`.
async fn merge_request_input(input: Value) -> laravel::Result<()> {
    let input: Map<String, Value> = serde_json::from_value(input)?;

    core::load().await?.merge_input(input);
    Ok(())
}

const CONFIGURED_DEFAULT_CHANNEL: &str = "configured_default_channel";

/// `config()->set('app.channel', $channel->code)`, for a channel the test creates with that code.
fn app_with_configured_default_channel() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.section_mut::<Bagisto>().channel = CONFIGURED_DEFAULT_CHANNEL.to_owned();
        })
        .create()
}

/// `config()->set('app.channel', 'wrong_channel_code')`.
fn app_with_wrong_default_channel() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.section_mut::<Bagisto>().channel = "wrong_channel_code".to_owned();
        })
        .create()
}

const CONFIGURED_BASE_CURRENCY: &str = "QBC";

/// `config()->set('app.currency', $currency->code)`, for a currency the test creates with that code.
fn app_with_configured_base_currency() -> Application {
    app::testing::configure()
        .with_config(|config, _| {
            config.section_mut::<Bagisto>().currency = CONFIGURED_BASE_CURRENCY.to_owned();
        })
        .create()
}

/// A lowercase random host under `.test`.
fn random_host() -> String {
    format!("{}.test", laravel::str::random(8).to_lowercase())
}

// ============================================================================
// Channels
// ============================================================================

#[laravel::test]
async fn should_list_every_channel(_app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let ids: Vec<u32> = core::load()
        .await?
        .all_channels()
        .iter()
        .map(|channel| channel.id)
        .collect();

    assert!(ids.contains(&channel.id));
    assert_eq!(ids.len() as u64, Channel::query().count().await?);
    Ok(())
}

#[laravel::test]
async fn should_resolve_the_current_channel_from_the_host_that_serves_it(_app: Application) -> laravel::Result<()> {
    let host = random_host();
    let channel = create!(Channel::factory() { hostname: format!("https://{host}") }).await?;

    let core = core::load().await?;

    assert_eq!(
        core.current_channel_for_host(&host).map(|current| current.id),
        Some(channel.id)
    );
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_first_channel_when_no_channel_serves_the_host(
    _app: Application,
) -> laravel::Result<()> {
    let first = Channel::query().first().await?.map(|channel| channel.id);

    let core = core::load().await?;

    assert_eq!(
        core.current_channel_for_host(&random_host()).map(|current| current.id),
        first
    );
    Ok(())
}

#[laravel::test]
async fn should_return_the_channel_set_as_the_current_one_along_with_its_code(
    _app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let core = core::load().await?;
    core.set_current_channel(channel.id);

    assert_eq!(core.current_channel().map(|current| current.id), Some(channel.id));
    assert_eq!(core.current_channel_code(), Some(channel.code.as_str()));
    Ok(())
}

#[laravel::test(app = app_with_configured_default_channel)]
async fn should_return_the_channel_configured_as_the_default_one() -> laravel::Result<()> {
    let channel = create!(Channel::factory() { code: CONFIGURED_DEFAULT_CHANNEL }).await?;

    let core = core::load().await?;

    assert_eq!(core.default_channel().map(|default| default.id), Some(channel.id));
    assert_eq!(core.default_channel_code(), Some(channel.code.as_str()));
    Ok(())
}

#[laravel::test(app = app_with_wrong_default_channel)]
async fn should_fall_back_to_the_first_channel_when_the_configured_default_channel_does_not_exist()
-> laravel::Result<()> {
    let first = Channel::query().first().await?.map(|channel| channel.id);

    let core = core::load().await?;

    assert_eq!(core.default_channel().map(|default| default.id), first);
    Ok(())
}

#[laravel::test]
async fn should_return_the_channel_set_as_the_default_one(_app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let core = core::load().await?;
    core.set_default_channel(channel.id);

    assert_eq!(core.default_channel().map(|default| default.id), Some(channel.id));
    assert_eq!(core.default_channel_code(), Some(channel.code.as_str()));
    Ok(())
}

#[laravel::test]
async fn should_return_the_channel_named_in_the_request(_app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    merge_request_input(json!({ "channel": channel.code })).await?;

    let core = core::current();

    assert_eq!(core.requested_channel().map(|requested| requested.id), Some(channel.id));
    assert_eq!(core.requested_channel_code(), Some(channel.code.clone()));
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_current_channel_when_the_request_names_none(_app: Application) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let core = core::load().await?;
    core.set_current_channel(channel.id);

    assert_eq!(core.requested_channel().map(|requested| requested.id), Some(channel.id));
    assert_eq!(core.requested_channel_code(), Some(channel.code.clone()));
    assert_eq!(core.requested_channel_code_with(false), None);
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_current_channel_when_the_request_names_one_the_store_does_not_have(
    _app: Application,
) -> laravel::Result<()> {
    let channel = Channel::factory().create().await?;

    let core = core::load().await?;
    core.set_current_channel(channel.id);

    merge_request_input(json!({ "channel": "not-a-channel" })).await?;

    let core = core::current();

    assert_eq!(core.requested_channel().map(|requested| requested.id), Some(channel.id));
    assert_eq!(
        core.requested_locale_code_in_requested_channel(),
        channel.resolve_locale_code(Some(&core.requested_locale_code())).await?
    );
    Ok(())
}

// ============================================================================
// Locales
// ============================================================================

#[laravel::test]
async fn should_list_every_locale_sorted_by_name(_app: Application) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    let core = core::load().await?;
    let locales = core.all_locales();

    let ids: Vec<u32> = locales.iter().map(|locale| locale.id).collect();
    let names: Vec<&str> = locales.iter().map(|locale| locale.name.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort();

    assert!(ids.contains(&locale.id));
    assert_eq!(names, sorted);
    Ok(())
}

#[laravel::test]
async fn should_return_the_locale_of_the_application_as_the_current_one(_app: Application) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    translator::set_locale(locale.code.clone());

    let core = core::load().await?;

    assert_eq!(core.current_locale().map(|current| current.id), Some(locale.id));
    Ok(())
}

#[laravel::test]
async fn should_return_the_locale_named_in_the_request_and_fall_back_to_the_application_locale(
    _app: Application,
) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    let core = core::load().await?;

    assert_eq!(core.requested_locale_code(), translator::locale());
    assert_eq!(core.requested_locale_code_with("locale", false), None);
    assert_eq!(core.requested_locale_codes(), vec![translator::locale()]);

    merge_request_input(json!({ "locale": locale.code })).await?;

    let core = core::current();

    assert_eq!(core.requested_locale().map(|requested| requested.id), Some(locale.id));
    assert_eq!(core.requested_locale_code(), locale.code);
    Ok(())
}

#[laravel::test]
async fn should_expand_the_all_option_of_the_locale_switcher_to_every_locale_code(
    _app: Application,
) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    core::load().await?;
    merge_request_input(json!({ "locale": "all" })).await?;

    let codes = core::current().requested_locale_codes();

    assert!(codes.contains(&locale.code));
    assert_eq!(codes.len() as u64, Locale::query().count().await?);
    Ok(())
}

// ============================================================================
// Price Formatting
// ============================================================================

async fn places_the_symbol_by_its_position((position, pattern): (&str, &str)) -> laravel::Result<()> {
    currency_of_new_current_channel(Some("₹"), Some(position), None).await?;

    assert_eq!(
        core::current().format_price(Some(1234.5), None),
        sprintf(pattern, "₹", "1,234.50")
    );
    Ok(())
}

#[laravel::test]
async fn should_place_the_symbol_of_the_current_currency_by_its_position__dataset_left(
    _app: Application,
) -> laravel::Result<()> {
    places_the_symbol_by_its_position(LEFT).await
}

#[laravel::test]
async fn should_place_the_symbol_of_the_current_currency_by_its_position__dataset_left_with_space(
    _app: Application,
) -> laravel::Result<()> {
    places_the_symbol_by_its_position(LEFT_WITH_SPACE).await
}

#[laravel::test]
async fn should_place_the_symbol_of_the_current_currency_by_its_position__dataset_right(
    _app: Application,
) -> laravel::Result<()> {
    places_the_symbol_by_its_position(RIGHT).await
}

#[laravel::test]
async fn should_place_the_symbol_of_the_current_currency_by_its_position__dataset_right_with_space(
    _app: Application,
) -> laravel::Result<()> {
    places_the_symbol_by_its_position(RIGHT_WITH_SPACE).await
}

async fn places_the_code_by_its_position((position, pattern): (&str, &str)) -> laravel::Result<()> {
    let currency = currency_of_new_current_channel(Some(""), Some(position), None).await?;

    assert_eq!(
        core::current().format_price(Some(1234.5), None),
        sprintf(pattern, &currency.code, "1,234.50")
    );
    Ok(())
}

#[laravel::test]
async fn should_place_the_code_of_the_current_currency_by_its_position_when_it_has_no_symbol__dataset_left(
    _app: Application,
) -> laravel::Result<()> {
    places_the_code_by_its_position(LEFT).await
}

#[laravel::test]
async fn should_place_the_code_of_the_current_currency_by_its_position_when_it_has_no_symbol__dataset_left_with_space(
    _app: Application,
) -> laravel::Result<()> {
    places_the_code_by_its_position(LEFT_WITH_SPACE).await
}

#[laravel::test]
async fn should_place_the_code_of_the_current_currency_by_its_position_when_it_has_no_symbol__dataset_right(
    _app: Application,
) -> laravel::Result<()> {
    places_the_code_by_its_position(RIGHT).await
}

#[laravel::test]
async fn should_place_the_code_of_the_current_currency_by_its_position_when_it_has_no_symbol__dataset_right_with_space(
    _app: Application,
) -> laravel::Result<()> {
    places_the_code_by_its_position(RIGHT_WITH_SPACE).await
}

#[laravel::test]
async fn should_format_a_price_in_the_currency_named_by_its_code(_app: Application) -> laravel::Result<()> {
    currency_of_new_current_channel(Some("₹"), Some(LEFT.0), None).await?;

    let currency = create!(Currency::factory() {
        symbol: "£",
        currency_position: RIGHT_WITH_SPACE.0,
    })
    .await?;

    let core = core::refresh().await?;

    assert_eq!(core.format_price(Some(1234.5), Some(&currency.code)), "1,234.50 £");
    Ok(())
}

#[laravel::test(app = app_with_configured_base_currency)]
async fn should_format_a_base_price_in_the_currency_configured_as_the_base_one() -> laravel::Result<()> {
    let currency = create!(Currency::factory() {
        code: CONFIGURED_BASE_CURRENCY,
        symbol: "₹",
        currency_position: LEFT_WITH_SPACE.0,
    })
    .await?;

    let core = core::load().await?;

    assert_eq!(core.base_currency_code(), currency.code);
    assert_eq!(core.format_base_price(Some(1234.5)), "₹ 1,234.50");
    Ok(())
}

#[laravel::test]
async fn should_format_a_missing_price_as_zero(_app: Application) -> laravel::Result<()> {
    currency_of_new_current_channel(Some("₹"), Some(LEFT.0), None).await?;

    assert_eq!(core::current().format_price(None, None), "₹0.00");
    Ok(())
}

#[laravel::test]
async fn should_use_the_separators_of_the_currency(_app: Application) -> laravel::Result<()> {
    let mut currency = currency_of_new_current_channel(Some("€"), Some(RIGHT_WITH_SPACE.0), None).await?;

    update!(currency {
        group_separator: ".",
        decimal_separator: ",",
    })
    .await?;

    let channel_id = core::current().current_channel().map(|channel| channel.id);
    let core = core::refresh().await?;
    if let Some(channel_id) = channel_id {
        core.set_current_channel(channel_id);
    }

    assert_eq!(core.format_price(Some(1234.5), None), "1.234,50 €");
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_locale_formatter_when_the_currency_has_no_position(
    _app: Application,
) -> laravel::Result<()> {
    currency_of_new_current_channel(None, None, Some("EUR")).await?;

    assert_eq!(core::current().format_price(Some(1234.5), None), "€1,234.50");
    Ok(())
}

#[laravel::test]
async fn should_hand_a_custom_symbol_to_the_locale_formatter_when_the_currency_has_no_position(
    _app: Application,
) -> laravel::Result<()> {
    currency_of_new_current_channel(Some("€"), None, Some("USD")).await?;

    assert_eq!(core::current().format_price(Some(1234.5), None), "€1,234.50");
    Ok(())
}

// ============================================================================
// Currency Conversion
// ============================================================================

#[laravel::test]
async fn should_convert_prices_to_and_from_the_current_currency_at_its_exchange_rate(
    _app: Application,
) -> laravel::Result<()> {
    currency_of_new_current_channel(Some("$"), Some(LEFT.0), None).await?;

    let currency = create!(Currency::factory() {
        symbol: "₹",
        currency_position: LEFT.0,
    })
    .await?;

    create!(CurrencyExchangeRate::factory() {
        target_currency: currency.id,
        rate: Decimal::from(2),
    })
    .await?;

    let core = core::refresh().await?;
    core.set_current_currency(&currency.code);

    assert_eq!(core.current_currency_code(), currency.code);
    assert_price(200.0, core.convert_price(100.0, None).await?, None);
    assert_price(100.0, core.convert_to_base_price(200.0, None).await?, None);
    assert_eq!(core.currency(100.0).await?, "₹200.00");
    Ok(())
}

#[laravel::test]
async fn should_leave_a_price_unchanged_when_the_currency_has_no_exchange_rate(
    _app: Application,
) -> laravel::Result<()> {
    let currency = Currency::factory().create().await?;

    let core = core::load().await?;

    assert_price(100.0, core.convert_price(100.0, Some(&currency.code)).await?, None);
    assert_price(
        100.0,
        core.convert_to_base_price(100.0, Some(&currency.code)).await?,
        None,
    );
    assert_price(100.0, core.convert_price(100.0, Some("NOPE")).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_base_currency_of_the_channel_when_the_current_currency_does_not_exist(
    _app: Application,
) -> laravel::Result<()> {
    let currency = currency_of_new_current_channel(Some("₹"), Some(LEFT.0), None).await?;

    let core = core::current();
    core.set_current_currency("NOPE");

    assert_eq!(core.current_currency().map(|current| current.id), Some(currency.id));
    Ok(())
}

// ============================================================================
// Upload Limit
// ============================================================================

// `UploadedFile::getMaxFilesize()` is PHP's `upload_max_filesize`; the Rust port accepts uploads
// up to the framework's `LimitUploads` default of 16 MB.
#[laravel::test]
async fn should_report_the_largest_upload_php_accepts_in_kilobytes(_app: Application) -> laravel::Result<()> {
    let core = core::load().await?;

    assert_eq!(core.max_upload_size(), (16 * 1024 * 1024) / 1024);
    Ok(())
}
