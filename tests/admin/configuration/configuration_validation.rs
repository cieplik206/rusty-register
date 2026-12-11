//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/ConfigurationValidationTest.php`.

use app::support::core;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, login_as_admin, merge, route, route_with, set_config};

/// `core()->getDefaultLocaleCodeFromDefaultChannel()` and `core()->getDefaultChannel()->code`.
async fn default_locale_and_channel() -> laravel::Result<(String, String)> {
    let core = core::load().await?;
    let channel = core.default_channel().expect("a default channel");
    let locale = core
        .channel_default_locale(channel)
        .map(|locale| locale.code.clone())
        .unwrap_or_default();

    Ok((locale, channel.code.clone()))
}

/// `overlongHeaderOfferPayload($extra)`: the header offer's redirection title, over its length
/// limit, with any extra request fields.
async fn overlong_header_offer_payload(extra: Value) -> laravel::Result<Value> {
    let (locale, channel) = default_locale_and_channel().await?;

    Ok(merge(
        json!({
            "locale": locale,
            "channel": channel,
            "general": {
                "content": {
                    "header_offer": {
                        "redirection_title": "a".repeat(30),
                    },
                },
            },
        }),
        extra,
    ))
}

/// `queryLengthPayload($min, $max)`: the storefront search box's query length bounds.
async fn query_length_payload(min: &str, max: &str) -> laravel::Result<Value> {
    let (locale, channel) = default_locale_and_channel().await?;

    Ok(json!({
        "locale": locale,
        "channel": channel,
        "search_engines": {
            "elastic": {
                "settings": {
                    "min_query_length": min,
                    "max_query_length": max,
                },
            },
        },
    }))
}

/// `route('admin.configuration.store', [$slug, $slug2])`.
fn store(slug: &str, slug2: &str) -> String {
    route_with("admin.configuration.store", vec![slug.into(), slug2.into()])
}

// Validation

#[laravel::test]
async fn should_validate_a_submitted_configuration_field_against_its_own_rules_when_the_request_describes_none(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(store("general", "content"))
        .with_session(admin_session(&admin))
        .json(overlong_header_offer_payload(json!({})).await?)
        .await
        .assert_unprocessable()
        .assert_invalid(&["general.content.header_offer.redirection_title"]);

    app.assert_database_missing(
        "core_config",
        json!({ "code": "general.content.header_offer.redirection_title", "value": "a".repeat(30) }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_ignore_the_rules_a_request_describes_for_a_configuration_field(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let keys = json!([json!({
        "key": "general.content.header_offer",
        "fields": [{ "name": "redirection_title", "validation": "nullable" }],
    })
    .to_string()]);

    app.post(store("general", "content"))
        .with_session(admin_session(&admin))
        .json(overlong_header_offer_payload(json!({ "keys": keys })).await?)
        .await
        .assert_unprocessable()
        .assert_invalid(&["general.content.header_offer.redirection_title"]);

    app.assert_database_missing(
        "core_config",
        json!({ "code": "general.content.header_offer.redirection_title", "value": "a".repeat(30) }),
    )
    .await;
    Ok(())
}

// Storefront

#[laravel::test]
async fn should_strip_script_from_the_footer_copyright_content_on_the_storefront(
    app: Application,
) -> laravel::Result<()> {
    set_config(&[(
        "general.content.footer.copyright_content",
        json!(r#"<a href="/page/about-us">About Us</a><script>alert(document.domain)</script>"#),
    )])
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_html(r#"<a href="/page/about-us">About Us</a>"#)
        .assert_dont_see_html("alert(document.domain)");
    Ok(())
}

// Search Query Length

#[laravel::test]
async fn should_refuse_a_search_query_length_whose_maximum_is_below_its_minimum(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(store("search_engines", "elastic"))
        .with_session(admin_session(&admin))
        .json(query_length_payload("10000", "0").await?)
        .await
        .assert_unprocessable()
        .assert_invalid(&["search_engines.elastic.settings.max_query_length"]);

    app.assert_database_missing(
        "core_config",
        json!({ "code": "search_engines.elastic.settings.max_query_length", "value": "0" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_search_query_length_that_lets_no_character_through(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(store("search_engines", "elastic"))
        .with_session(admin_session(&admin))
        .json(query_length_payload("0", "0").await?)
        .await
        .assert_unprocessable()
        .assert_invalid(&["search_engines.elastic.settings.max_query_length"]);
    Ok(())
}

#[laravel::test]
async fn should_accept_a_search_query_length_the_storefront_can_use(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(store("search_engines", "elastic"))
        .with_session(admin_session(&admin))
        .json(query_length_payload("3", "128").await?)
        .await
        .assert_redirect();

    app.assert_database_has(
        "core_config",
        json!({ "code": "search_engines.elastic.settings.max_query_length", "value": "128" }),
    )
    .await;
    Ok(())
}
