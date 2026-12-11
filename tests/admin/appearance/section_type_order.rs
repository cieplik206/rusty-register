//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionTypeOrderTest.php`.

use app::models::core::Channel;
use app::models::theme::Section;
use app::support::core::config;
use app::theme::{InvalidSectionType, SectionTypeEnum, section_schema};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::fixtures::{self, HERO_SECTION, NARROW_FOOTER_LINKS, PREMIUM_PRODUCT_CAROUSEL, PRODUCT_CAROUSEL_OVERRIDE};
use super::{default_theme_config, register_shop_theme, theme_route};
use crate::support::{admin_session, login_as_admin};

/// `themeDeclaringSections($sections)`: registers a storefront theme declaring the given section
/// types, active on a channel of its own. An enum case is declared by its value.
async fn theme_declaring_sections(sections: Value) -> laravel::Result<Channel> {
    fixtures::register();

    register_shop_theme(
        "ordered",
        json!({
            "name": "Ordered",
            "customize": { "sections": sections },
        }),
    );

    create!(Channel::factory() { theme: Some("ordered".to_owned()) }).await
}

/// `offeredCodes($themeCode)`: the codes of the section types a theme offers, in the order the
/// editor lists them.
fn offered_codes(theme_code: &str) -> Vec<String> {
    section_schema::types(Some(theme_code))
        .into_iter()
        .map(|r#type| r#type.code)
        .collect()
}

/// `SectionTypeEnum::getValues()`, owned.
fn enum_values() -> Vec<String> {
    SectionTypeEnum::values().into_iter().map(str::to_owned).collect()
}

/// `...SectionTypeEnum::cases()` and `...SectionTypeEnum::getValues()` spread into a declaration:
/// a case is declared by its value.
fn enum_cases() -> Vec<Value> {
    SectionTypeEnum::values().into_iter().map(Value::from).collect()
}

// Declared Order

#[laravel::test]
async fn should_declare_the_default_theme_section_types_explicitly_in_enum_order(
    _app: Application,
) -> laravel::Result<()> {
    assert_eq!(
        config::get("themes.shop.default.customize.sections").cloned(),
        Some(Value::Array(enum_cases()))
    );

    assert_eq!(offered_codes("default"), enum_values());
    Ok(())
}

#[laravel::test]
async fn should_keep_the_enum_order_for_a_theme_that_declares_no_sections(_app: Application) -> laravel::Result<()> {
    let mut ordered = default_theme_config();

    if let Some(theme) = ordered.as_object_mut() {
        theme.remove("customize");
        theme.insert("name".to_owned(), json!("Ordered"));
    }

    config::set("themes.shop.ordered", ordered);

    assert!(
        config::get("themes.shop.ordered")
            .and_then(|theme| theme.get("customize"))
            .is_none()
    );

    assert_eq!(offered_codes("ordered"), enum_values());
    Ok(())
}

#[laravel::test]
async fn should_offer_a_theme_core_types_in_exactly_the_order_it_lists_their_codes(
    _app: Application,
) -> laravel::Result<()> {
    theme_declaring_sections(json!([
        SectionTypeEnum::ProductCarousel.value(),
        SectionTypeEnum::ImageCarousel.value(),
        SectionTypeEnum::CategoryCarousel.value(),
    ]))
    .await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![
            SectionTypeEnum::ProductCarousel.value(),
            SectionTypeEnum::ImageCarousel.value(),
            SectionTypeEnum::CategoryCarousel.value(),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_order_a_theme_own_section_types_alongside_core_ones_however_each_is_declared(
    _app: Application,
) -> laravel::Result<()> {
    theme_declaring_sections(json!([
        HERO_SECTION,
        SectionTypeEnum::StaticContent.value(),
        SectionTypeEnum::ProductCarousel.value(),
        PREMIUM_PRODUCT_CAROUSEL,
        SectionTypeEnum::ImageCarousel.class_name(),
    ]))
    .await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![
            "hero",
            SectionTypeEnum::StaticContent.value(),
            SectionTypeEnum::ProductCarousel.value(),
            "premium_product_carousel",
            SectionTypeEnum::ImageCarousel.value(),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_follow_the_explicitly_ordered_types_with_the_remaining_core_types_in_enum_order(
    _app: Application,
) -> laravel::Result<()> {
    let mut sections = vec![json!(HERO_SECTION), json!(SectionTypeEnum::ServicesContent.value())];
    sections.extend(enum_cases());

    theme_declaring_sections(Value::Array(sections)).await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![
            "hero",
            SectionTypeEnum::ServicesContent.value(),
            SectionTypeEnum::ImageCarousel.value(),
            SectionTypeEnum::ProductCarousel.value(),
            SectionTypeEnum::CategoryCarousel.value(),
            SectionTypeEnum::FooterLinks.value(),
            SectionTypeEnum::StaticContent.value(),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_lead_with_a_theme_own_type_and_fill_in_the_rest_from_the_spread_enum_cases(
    _app: Application,
) -> laravel::Result<()> {
    let mut sections = vec![json!(HERO_SECTION), json!(SectionTypeEnum::StaticContent.value())];
    sections.extend(enum_cases());

    theme_declaring_sections(Value::Array(sections)).await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![
            "hero",
            SectionTypeEnum::StaticContent.value(),
            SectionTypeEnum::ImageCarousel.value(),
            SectionTypeEnum::ProductCarousel.value(),
            SectionTypeEnum::CategoryCarousel.value(),
            SectionTypeEnum::FooterLinks.value(),
            SectionTypeEnum::ServicesContent.value(),
        ]
    );
    Ok(())
}

// Type Overrides

#[laravel::test]
async fn should_let_a_theme_replace_a_core_type_ahead_of_the_spread_enum_cases(
    _app: Application,
) -> laravel::Result<()> {
    let mut sections = vec![json!(NARROW_FOOTER_LINKS)];
    sections.extend(enum_cases());

    theme_declaring_sections(Value::Array(sections)).await?;

    assert_eq!(
        section_schema::type_(Some("ordered"), Some(SectionTypeEnum::FooterLinks.value())).map(|r#type| r#type.class),
        Some(NARROW_FOOTER_LINKS.to_owned())
    );

    assert_eq!(offered_codes("ordered").len(), SectionTypeEnum::CASES.len());
    Ok(())
}

#[laravel::test]
async fn should_keep_a_theme_override_of_a_core_type_where_the_theme_first_declares_it(
    _app: Application,
) -> laravel::Result<()> {
    let mut sections = vec![json!(PRODUCT_CAROUSEL_OVERRIDE)];
    sections.extend(SectionTypeEnum::class_names().into_iter().map(Value::from));

    theme_declaring_sections(Value::Array(sections)).await?;

    let types = section_schema::types(Some("ordered"));

    assert_eq!(
        types.first().map(|r#type| r#type.code()),
        Some(SectionTypeEnum::ProductCarousel.value())
    );

    assert_eq!(
        types
            .iter()
            .find(|r#type| r#type.code() == SectionTypeEnum::ProductCarousel.value())
            .map(|r#type| r#type.class.as_str()),
        Some(PRODUCT_CAROUSEL_OVERRIDE)
    );

    assert_eq!(types.len(), SectionTypeEnum::CASES.len());
    Ok(())
}

// Duplicate Declarations

#[laravel::test]
async fn should_list_a_type_declared_more_than_once_a_single_time_where_it_first_appears(
    app: Application,
) -> laravel::Result<()> {
    theme_declaring_sections(json!([
        SectionTypeEnum::ImageCarousel.value(),
        SectionTypeEnum::ImageCarousel.class_name(),
        SectionTypeEnum::ProductCarousel.value(),
        SectionTypeEnum::ImageCarousel.value(),
        SectionTypeEnum::ProductCarousel.value(),
    ]))
    .await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![
            SectionTypeEnum::ImageCarousel.value(),
            SectionTypeEnum::ProductCarousel.value(),
        ]
    );

    let admin = login_as_admin().await?;

    let response = app
        .get(theme_route("admin.appearance.sections.index", "ordered", None))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let html = response.text();

    assert_eq!(
        html.matches(&format!(r#""code":"{}""#, SectionTypeEnum::ImageCarousel.value()))
            .count(),
        1
    );
    Ok(())
}

// Invalid Declarations

#[laravel::test]
async fn should_skip_and_report_a_declared_entry_that_is_not_a_section_type_keeping_the_rest(
    app: Application,
) -> laravel::Result<()> {
    theme_declaring_sections(json!([
        "hero_without_a_class",
        "stdClass",
        "Webkul\\Missing\\Sections\\Banner",
        42,
        ["nested"],
        SectionTypeEnum::ImageCarousel.value(),
        HERO_SECTION,
    ]))
    .await?;

    assert_eq!(
        offered_codes("ordered"),
        vec![SectionTypeEnum::ImageCarousel.value(), "hero"]
    );

    let admin = login_as_admin().await?;

    // `Exceptions::fake()` with `assertReported` on the messages naming `hero_without_a_class` and
    // `[int]`: the framework records what a request reports, by error type, so the listing that
    // resolves the theme's types reports `InvalidSectionType`.
    app.get(theme_route("admin.appearance.sections.index", "ordered", None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_reported::<InvalidSectionType>();
    Ok(())
}

// Editor Order

#[laravel::test]
async fn should_hand_the_editor_the_section_types_already_in_the_theme_order(app: Application) -> laravel::Result<()> {
    theme_declaring_sections(json!([
        HERO_SECTION,
        SectionTypeEnum::FooterLinks.value(),
        SectionTypeEnum::ProductCarousel.value(),
        SectionTypeEnum::ImageCarousel.value(),
    ]))
    .await?;

    let admin = login_as_admin().await?;

    let footer = format!(r#""code":"{}""#, SectionTypeEnum::FooterLinks.value());
    let product = format!(r#""code":"{}""#, SectionTypeEnum::ProductCarousel.value());
    let image = format!(r#""code":"{}""#, SectionTypeEnum::ImageCarousel.value());

    app.get(theme_route("admin.appearance.sections.index", "ordered", None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_in_order(&[r#""code":"hero""#, &footer, &product, &image]);
    Ok(())
}

#[laravel::test]
async fn should_leave_the_order_of_the_sections_already_placed_on_the_page_alone(
    app: Application,
) -> laravel::Result<()> {
    let channel = theme_declaring_sections(json!([
        SectionTypeEnum::StaticContent.value(),
        SectionTypeEnum::ProductCarousel.value(),
    ]))
    .await?;

    for (name, r#type) in [
        ("First Placed Carousel", SectionTypeEnum::ProductCarousel),
        ("Second Placed Content", SectionTypeEnum::StaticContent),
    ] {
        create!(Section::factory() {
            name: name,
            r#type: r#type.value(),
            sort_order: if r#type == SectionTypeEnum::ProductCarousel { 1 } else { 2 },
            channel_id: channel.id,
            theme_code: Some("ordered".to_owned()),
        })
        .await?;
    }

    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", "ordered", None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_in_order(&["First Placed Carousel", "Second Placed Content"]);

    let names: Vec<String> = Section::query()
        .filter(Section::theme_code.eq("ordered"))
        .order_by(Section::sort_order)
        .pluck(Section::name)
        .await?;

    assert_eq!(names, vec!["First Placed Carousel", "Second Placed Content"]);
    Ok(())
}

// Unlisted Types

#[laravel::test]
async fn should_still_resolve_a_stored_section_of_a_core_type_the_theme_no_longer_lists(
    _app: Application,
) -> laravel::Result<()> {
    theme_declaring_sections(json!([SectionTypeEnum::ImageCarousel.value()])).await?;

    assert!(!offered_codes("ordered").contains(&SectionTypeEnum::StaticContent.value().to_owned()));

    // `Section::factory()->make([...])->getTypeInstance()`: an unsaved section resolves its type
    // through `SectionSchema::type` with its theme code and type, as `type_instance` does.
    assert_eq!(
        section_schema::type_(Some("ordered"), Some(SectionTypeEnum::StaticContent.value())).map(|r#type| r#type.code),
        Some(SectionTypeEnum::StaticContent.value().to_owned())
    );
    Ok(())
}
