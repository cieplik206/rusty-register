//! Port of `packages/Webkul/FPC/tests/Feature/FullPageCacheConfigurationTest.php`.

use app::fpc::cache_profile::{self, FullPageCacheProfile};
use app::support::core::config;
use app::support::translator::trans_in;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `configSection($key)`: one section of the admin's system configuration, by key.
fn config_section(key: &str) -> Option<&'static Value> {
    config::get("core")?
        .as_array()?
        .iter()
        .find(|section| section["key"].as_str() == Some(key))
}

/// `configField($sectionKey, $name)`: one field of a system configuration section, by name.
fn config_field(section_key: &str, name: &str) -> Option<&'static Value> {
    config_section(section_key)?
        .get("fields")?
        .as_array()?
        .iter()
        .find(|field| field["name"].as_str() == Some(name))
}

/// The `with()` of the translations test: the admin's locale directories.
fn assert_translated_in(locale: &str) {
    let keys = [
        "admin::app.configuration.index.cache-management.full-page-cache.title",
        "admin::app.configuration.index.cache-management.full-page-cache.info",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.title",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.info",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.enabled",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.enabled-info",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.lifetime",
        "admin::app.configuration.index.cache-management.full-page-cache.settings.lifetime-info",
    ];

    for key in keys {
        assert_ne!(
            trans_in(key, &[], locale),
            key,
            "{key} is missing from the {locale} locale."
        );
    }
}

// Cache Profile

#[laravel::test]
async fn should_drive_the_page_cache_through_the_profile_that_reads_the_admin_settings(_app: Application) {
    assert_eq!(
        cache_profile::configured_profile(),
        std::any::type_name::<FullPageCacheProfile>()
    );
}

// Configuration Section

#[laravel::test]
async fn should_offer_full_page_cache_under_cache_management_after_general(_app: Application) {
    let section = config_section("cache_management.full_page_cache");

    let general = config_section("cache_management.general").expect("the General section exists");

    let section = section.expect("the Full Page Cache section exists");
    assert!(section["sort"].as_i64() > general["sort"].as_i64());
}

#[laravel::test]
async fn should_give_the_full_page_cache_section_an_icon_of_its_own(_app: Application) {
    let icon = config_section("cache_management.full_page_cache").expect("the section exists")["icon"]
        .as_str()
        .unwrap_or_default();

    let path = laravel::config()
        .app
        .resource_path(format!("themes/admin/assets/images/{icon}"));

    let general_icon = config_section("cache_management.general").and_then(|section| section["icon"].as_str());

    assert_ne!(Some(icon), general_icon);
    assert!(path.exists(), "The configured icon {icon} does not exist.");
}

// Configuration Fields

#[laravel::test]
async fn should_turn_the_page_cache_on_by_default_so_an_upgrade_does_not_silently_disable_it(_app: Application) {
    let field = config_field("cache_management.full_page_cache.settings", "enabled").expect("the field exists");

    assert_eq!(field["type"], json!("boolean"));
    assert_eq!(field["default"], json!(1));
}

#[laravel::test]
async fn should_accept_only_a_positive_number_of_minutes_as_the_cache_lifetime(_app: Application) {
    let field = config_field("cache_management.full_page_cache.settings", "lifetime").expect("the field exists");

    assert_eq!(field["validation"], json!("nullable|numeric|min:1"));
}

/// `it('should keep the settings store wide, not per channel or per locale')`.
fn assert_store_wide(name: &str) {
    let field = config_field("cache_management.full_page_cache.settings", name).expect("the field exists");

    assert_eq!(field["channel_based"], json!(false));
    assert_eq!(field["locale_based"], json!(false));
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_keep_the_settings_store_wide_not_per_channel_or_per_locale__enabled(_app: Application) {
    assert_store_wide("enabled");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_keep_the_settings_store_wide_not_per_channel_or_per_locale__lifetime(_app: Application) {
    assert_store_wide("lifetime");
}

// Translations

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__ar(_app: Application) {
    assert_translated_in("ar");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__bn(_app: Application) {
    assert_translated_in("bn");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__ca(_app: Application) {
    assert_translated_in("ca");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__de(_app: Application) {
    assert_translated_in("de");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__en(_app: Application) {
    assert_translated_in("en");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__es(_app: Application) {
    assert_translated_in("es");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__fa(_app: Application) {
    assert_translated_in("fa");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__fr(_app: Application) {
    assert_translated_in("fr");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__he(_app: Application) {
    assert_translated_in("he");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__hi_in(_app: Application) {
    assert_translated_in("hi_IN");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__id(_app: Application) {
    assert_translated_in("id");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__it(_app: Application) {
    assert_translated_in("it");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__ja(_app: Application) {
    assert_translated_in("ja");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__nl(_app: Application) {
    assert_translated_in("nl");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__pl(_app: Application) {
    assert_translated_in("pl");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__pt_br(_app: Application) {
    assert_translated_in("pt_BR");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__ro(_app: Application) {
    assert_translated_in("ro");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__ru(_app: Application) {
    assert_translated_in("ru");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__sin(_app: Application) {
    assert_translated_in("sin");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__sw(_app: Application) {
    assert_translated_in("sw");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__tr(_app: Application) {
    assert_translated_in("tr");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__uk(_app: Application) {
    assert_translated_in("uk");
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_translate_every_full_page_cache_string_in_every_admin_locale__zh_cn(_app: Application) {
    assert_translated_in("zh_CN");
}
