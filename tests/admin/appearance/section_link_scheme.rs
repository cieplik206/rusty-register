//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionLinkSchemeTest.php`.

use app::models::theme::Section;
use app::theme::SectionTypeEnum;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{default_channel, draft_options_of, locale, section_route, set_options};
use crate::support::{admin_session, assert_see_text, login_as_admin, route};

/// `sectionOfTypeWithOptions($type, $options)`: the published section of a type on the default
/// channel, created when the channel has none, holding the given options.
async fn section_of_type_with_options(r#type: &str, options: Value) -> laravel::Result<Section> {
    let channel = default_channel().await?;

    let theme_code = channel
        .theme
        .clone()
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned());

    let existing = Section::query()
        .filter(Section::channel_id.eq(channel.id))
        .filter(Section::theme_code.eq(theme_code.clone()))
        .filter(Section::r#type.eq(r#type))
        .first()
        .await?;

    let mut section = match existing {
        Some(section) => section,
        None => {
            create!(Section::factory() {
                channel_id: channel.id,
                theme_code: Some(theme_code),
                r#type: r#type,
                status: true,
            })
            .await?
        }
    };

    update!(section { status: true }).await?;

    set_options(&section, &locale(), options).await?;

    Section::find_or_fail(section.id).await
}

/// `draftOptionsOf($section)`: the draft options of a section in the current locale.
async fn draft_options(section: &Section) -> laravel::Result<Value> {
    Ok(draft_options_of(section, &locale()).await?.unwrap_or(Value::Null))
}

/// `collect($links)->pluck($key)->all()`.
fn pluck(links: &Value, key: &str) -> Vec<Value> {
    links
        .as_array()
        .into_iter()
        .flatten()
        .map(|link| link.get(key).cloned().unwrap_or(Value::Null))
        .collect()
}

// Drafts

#[laravel::test]
async fn should_clear_a_footer_link_that_would_run_script_when_a_draft_is_saved(
    app: Application,
) -> laravel::Result<()> {
    let section = section_of_type_with_options(SectionTypeEnum::FooterLinks.value(), json!([])).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": {
                "columns": [
                    {
                        "links": [
                            { "title": "Script", "url": "javascript:alert(document.domain)" },
                            { "title": "Obfuscated", "url": " JaVa\tScRiPt:alert(1)" },
                            { "title": "Data", "url": "data:text/html,<script>alert(1)</script>" },
                            { "title": "About", "url": "https://example.com/about" },
                            { "title": "Contact", "url": "/page/contact-us" },
                            { "title": "Mail", "url": "mailto:support@example.com" },
                        ],
                    },
                ],
            },
        }))
        .await
        .assert_ok();

    assert_eq!(
        pluck(&draft_options(&section).await?["column_1"], "url"),
        vec![
            json!(""),
            json!(""),
            json!(""),
            json!("https://example.com/about"),
            json!("/page/contact-us"),
            json!("mailto:support@example.com"),
        ]
    );
    Ok(())
}

#[laravel::test]
async fn should_clear_a_slide_link_that_would_run_script_when_a_draft_is_saved(
    app: Application,
) -> laravel::Result<()> {
    let section = section_of_type_with_options(SectionTypeEnum::ImageCarousel.value(), json!({ "images": [] })).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": {
                "images": [
                    { "image": "storage/theme/1/slide.webp", "title": "Script", "link": "javascript:alert(1)" },
                    { "image": "storage/theme/1/slide.webp", "title": "Sale", "link": "https://example.com/sale" },
                ],
            },
        }))
        .await
        .assert_ok();

    assert_eq!(
        pluck(&draft_options(&section).await?["images"], "link"),
        vec![json!(""), json!("https://example.com/sale")]
    );
    Ok(())
}

// Storefront

#[laravel::test]
async fn should_never_render_a_stored_footer_link_that_would_run_script_on_the_storefront(
    app: Application,
) -> laravel::Result<()> {
    section_of_type_with_options(
        SectionTypeEnum::FooterLinks.value(),
        json!({
            "column_1": [
                { "title": "Stored Before The Fix", "url": "javascript:alert(document.domain)" },
            ],
        }),
    )
    .await?;

    let response = app.get(route("shop.home.index")).await;

    response.assert_ok();
    assert_see_text(&response, "Stored Before The Fix");
    response.assert_dont_see_html("javascript:alert");
    Ok(())
}
