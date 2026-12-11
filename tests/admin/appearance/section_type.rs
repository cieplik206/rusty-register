//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionTypeTest.php`.

use app::models::core::Channel;
use app::models::theme::Section;
use app::support::translator::trans;
use app::theme::section_types::{self, SectionType};
use app::theme::{SectionTypeEnum, section_schema};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::fixtures::{self, DEALS_CAROUSEL, LOOKBOOK_SECTION};
use super::{
    default_channel, draft_options_of, locale, register_shop_theme, section_route, set_options, theme_of, theme_route,
};
use crate::support::{admin_session, login_as_admin, route};

/// `activeStudioTheme($sections)`: registers a storefront theme offering the given section types,
/// active on a channel of its own.
async fn active_studio_theme(sections: Value) -> laravel::Result<Channel> {
    fixtures::register();

    register_shop_theme(
        "studio",
        json!({
            "name": "Studio",
            "customize": { "sections": sections },
        }),
    );

    create!(Channel::factory() { theme: Some("studio".to_owned()) }).await
}

/// `retiredSection()`: a live section of a type no theme offers, as one left behind by a removed
/// theme package.
async fn retired_section() -> laravel::Result<Section> {
    let channel = default_channel().await?;

    let section = create!(Section::factory() {
        r#type: "retired_type",
        name: "Retired Section",
        status: true,
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
    })
    .await?;

    set_options(&section, &locale(), json!({ "legacy": "kept" })).await?;

    Ok(section)
}

/// `$types->keys()->all()`.
fn codes(types: &[SectionType]) -> Vec<String> {
    types.iter().map(|r#type| r#type.code().to_owned()).collect()
}

// Offered Types

#[laravel::test]
async fn should_offer_the_default_theme_every_core_section_type(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        codes(&section_schema::types(Some("default"))),
        SectionTypeEnum::values()
    );
    Ok(())
}

#[laravel::test]
async fn should_offer_only_the_section_types_a_theme_declares_in_its_order(_app: Application) -> laravel::Result<()> {
    active_studio_theme(json!([
        LOOKBOOK_SECTION,
        SectionTypeEnum::ImageCarousel.class_name(),
        DEALS_CAROUSEL,
    ]))
    .await?;

    assert_eq!(
        codes(&section_schema::types(Some("studio"))),
        vec!["lookbook", SectionTypeEnum::ImageCarousel.value(), "deals_carousel"]
    );
    Ok(())
}

#[laravel::test]
async fn should_let_a_theme_offer_no_section_types_at_all(_app: Application) -> laravel::Result<()> {
    active_studio_theme(json!([])).await?;

    assert!(section_schema::types(Some("studio")).is_empty());
    Ok(())
}

// Type Validation

#[laravel::test]
async fn should_keep_a_theme_own_product_section_type_out_of_every_other_theme(
    app: Application,
) -> laravel::Result<()> {
    let studio = active_studio_theme(json!([DEALS_CAROUSEL])).await?;

    assert!(
        !section_schema::types(Some("default"))
            .iter()
            .any(|r#type| r#type.code() == "deals_carousel")
    );

    let channel = default_channel().await?;

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_of(&channel),
        Some(&channel.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Deals On Default",
        "type": "deals_carousel",
    }))
    .await
    .assert_invalid(&["type"]);

    app.post(theme_route(
        "admin.appearance.sections.store",
        "studio",
        Some(&studio.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Deals On Studio",
        "type": "deals_carousel",
    }))
    .await
    .assert_ok()
    .assert_json_path("section.type", "deals_carousel");
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_core_section_type_the_theme_does_not_offer(app: Application) -> laravel::Result<()> {
    let studio = active_studio_theme(json!([DEALS_CAROUSEL])).await?;

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        "studio",
        Some(&studio.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Plain Carousel",
        "type": SectionTypeEnum::ProductCarousel.value(),
    }))
    .await
    .assert_invalid(&["type"]);
    Ok(())
}

// Field Schema

#[laravel::test]
async fn should_extend_a_core_section_type_field_schema_from_the_theme_own_type(
    _app: Application,
) -> laravel::Result<()> {
    active_studio_theme(json!([DEALS_CAROUSEL])).await?;

    let schema = section_schema::for_("deals_carousel", Some("studio")).await?;

    let filters = schema
        .iter()
        .find(|field| field["key"] == "filters")
        .expect("the schema has filters");

    let keys: Vec<&Value> = filters["keys"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|key| &key["value"])
        .collect();

    for value in ["sort", "limit", "on_sale"] {
        assert!(keys.contains(&&json!(value)), "the filters offer {value}");
    }
    Ok(())
}

// Titles And Icons

#[laravel::test]
async fn should_hand_the_editor_the_title_icon_and_flags_of_each_type_the_theme_offers(
    app: Application,
) -> laravel::Result<()> {
    active_studio_theme(json!([LOOKBOOK_SECTION, DEALS_CAROUSEL])).await?;

    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", "studio", None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html(r#""code":"lookbook","title":"Lookbook","icon":"icon-cms","is_singleton":true"#)
        .assert_see_html(r#""code":"deals_carousel""#)
        .assert_see_html(r#""icon":"icon-sales""#)
        .assert_dont_see_html(&format!(r#""code":"{}""#, SectionTypeEnum::StaticContent.value()));
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_core_section_type_title_and_icon(_app: Application) -> laravel::Result<()> {
    let r#type = section_schema::type_(Some("default"), Some(SectionTypeEnum::ProductCarousel.value()))
        .expect("the default theme offers product carousels");

    assert_eq!(
        r#type.title(),
        trans("admin::app.appearance.sections.create.type.product-carousel", &[])
    );
    assert_eq!(r#type.icon(), "icon-product");
    assert!(!r#type.is_singleton());
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_a_title_and_icon_when_a_section_type_declares_neither(
    _app: Application,
) -> laravel::Result<()> {
    let r#type = fixtures::lookbook_section();

    assert_eq!(r#type.title(), "Lookbook");
    assert_eq!(r#type.icon(), "icon-cms");
    assert_eq!(r#type.fields().await?, Vec::<Value>::new());
    Ok(())
}

// Singletons

#[laravel::test]
async fn should_refuse_a_second_section_of_a_theme_own_singleton_type(app: Application) -> laravel::Result<()> {
    let studio = active_studio_theme(json!([LOOKBOOK_SECTION])).await?;

    create!(Section::factory() {
        r#type: "lookbook",
        channel_id: studio.id,
        theme_code: Some("studio".to_owned()),
    })
    .await?;

    let admin = login_as_admin().await?;

    let message = trans(
        "admin::app.appearance.sections.create.singleton-exists",
        &[("type", "Lookbook")],
    );

    app.post(theme_route(
        "admin.appearance.sections.store",
        "studio",
        Some(&studio.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Second Lookbook",
        "type": "lookbook",
    }))
    .await
    .assert_invalid_messages(&[("type", &message)]);
    Ok(())
}

// Retired Types

#[laravel::test]
async fn should_hand_the_editor_an_empty_schema_for_a_stored_type_the_theme_no_longer_offers(
    app: Application,
) -> laravel::Result<()> {
    let section = retired_section().await?;

    let admin = login_as_admin().await?;

    app.get(section_route("admin.appearance.sections.fields", &section))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("schema", json!([]))
        .assert_json_path("options.legacy", "kept");
    Ok(())
}

#[laravel::test]
async fn should_still_list_a_stored_type_the_theme_no_longer_offers(app: Application) -> laravel::Result<()> {
    retired_section().await?;

    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    app.get(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        None,
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see_html(r#""type":"retired_type""#);
    Ok(())
}

#[laravel::test]
async fn should_still_preview_a_page_holding_a_stored_type_the_theme_no_longer_offers(
    app: Application,
) -> laravel::Result<()> {
    let section = retired_section().await?;

    let admin = login_as_admin().await?;

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html(&format!("data-section-id=\"{}\"", section.id));
    Ok(())
}

#[laravel::test]
async fn should_still_clean_static_content_a_theme_stopped_offering(app: Application) -> laravel::Result<()> {
    let studio = active_studio_theme(json!([DEALS_CAROUSEL])).await?;

    let section = create!(Section::factory() {
        r#type: SectionTypeEnum::StaticContent.value(),
        channel_id: studio.id,
        theme_code: Some("studio".to_owned()),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": { "html": "<p>Safe</p><script>alert(1)</script>" },
        }))
        .await
        .assert_ok();

    let draft = draft_options_of(&section, &locale()).await?.unwrap_or(Value::Null);
    let html = draft["html"].as_str().unwrap_or_default();

    assert!(html.contains("<p>Safe</p>"));
    assert!(!html.contains("<script"));
    Ok(())
}

// Core Types

/// `app($case->getClassName())->getCode()`.
fn implement_every_core_section_type_with_a_class_of_the_same_code(case: SectionTypeEnum) {
    let r#type = section_types::make(case.class_name()).expect("the class is a section type");

    assert_eq!(r#type.code(), case.value());
}

macro_rules! implement_every_core_section_type_with_a_class_of_the_same_code {
    ($($name:ident => $case:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(_app: Application) -> laravel::Result<()> {
                implement_every_core_section_type_with_a_class_of_the_same_code($case);
                Ok(())
            }
        )+
    };
}

implement_every_core_section_type_with_a_class_of_the_same_code! {
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_9dff642e => SectionTypeEnum::ImageCarousel,
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_d9262c35 => SectionTypeEnum::ProductCarousel,
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_830b6cdb => SectionTypeEnum::CategoryCarousel,
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_8e180feb => SectionTypeEnum::FooterLinks,
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_190a4033 => SectionTypeEnum::StaticContent,
    should_implement_every_core_section_type_with_a_class_of_the_same_code__webkul_theme_enums_section_type_enum_e_1d43138c => SectionTypeEnum::ServicesContent,
}

#[laravel::test]
async fn should_keep_the_deprecated_model_constants_in_step_with_the_enum(_app: Application) -> laravel::Result<()> {
    assert_eq!(Section::TYPES.to_vec(), SectionTypeEnum::values());
    assert_eq!(Section::FOOTER_LINKS, SectionTypeEnum::FooterLinks.value());
    assert_eq!(Section::STATIC_CONTENT, SectionTypeEnum::StaticContent.value());
    Ok(())
}

#[laravel::test]
async fn should_mark_only_the_footer_and_the_service_promises_as_drawn_by_the_layout(
    _app: Application,
) -> laravel::Result<()> {
    let mut layout: Vec<String> = section_schema::types(None)
        .into_iter()
        .filter(SectionType::renders_in_layout)
        .map(|r#type| r#type.code)
        .collect();

    layout.sort();

    let mut expected = vec![
        SectionTypeEnum::FooterLinks.value().to_owned(),
        SectionTypeEnum::ServicesContent.value().to_owned(),
    ];

    expected.sort();

    assert_eq!(layout, expected);
    Ok(())
}

// Type Resolution

#[laravel::test]
async fn should_resolve_a_stored_section_to_the_type_its_theme_handles_it_with(
    _app: Application,
) -> laravel::Result<()> {
    active_studio_theme(json!([DEALS_CAROUSEL])).await?;

    // `Section::factory()->make([...])->getTypeInstance()`: an unsaved section resolves its type
    // through `SectionSchema::type` with its theme code and type, as `type_instance` does.
    let instance = section_schema::type_(Some("studio"), Some("deals_carousel"));

    assert_eq!(instance.map(|r#type| r#type.class), Some(DEALS_CAROUSEL.to_owned()));

    assert_eq!(section_schema::type_(Some("default"), Some("deals_carousel")), None);
    Ok(())
}
