//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionTest.php`.

use std::collections::HashSet;

use app::models::category::Category;
use app::models::core::Channel;
use app::models::theme::Section;
use app::support::routes;
use app::support::translator::trans;
use app::theme::{SectionTypeEnum, section_schema};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{default_channel, delete_sections_of_type, locale, options_of, section_route, theme_of, theme_route};
use crate::support::{admin_session, assert_model_wise, assert_see_text, fake, form_fields, login_as_admin};

/// `channelWithoutFooter()`: the default channel, with every footer removed so the single footer
/// rule starts from a known point.
async fn channel_without_footer() -> laravel::Result<Channel> {
    let channel = default_channel().await?;

    delete_sections_of_type(SectionTypeEnum::FooterLinks.value()).await?;

    Ok(channel)
}

/// `$channel->theme ?: 'default'`.
fn theme_or_default(channel: &Channel) -> String {
    channel
        .theme
        .clone()
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned())
}

/// `sectionFilterKey($type, $key)`: one filter a section type offers, found by the key it is
/// stored under.
async fn section_filter_key(r#type: &str, key: &str) -> laravel::Result<Value> {
    let all = section_schema::all(None).await?;

    let filters = all
        .get(r#type)
        .and_then(Value::as_array)
        .and_then(|fields| fields.iter().find(|field| field["key"] == json!("filters")))
        .cloned()
        .unwrap_or(Value::Null);

    let filter = filters["keys"]
        .as_array()
        .and_then(|keys| keys.iter().find(|filter| filter["value"] == json!(key)))
        .cloned();

    assert!(filter.is_some(), "{type} offers no {key} filter");

    Ok(filter.unwrap_or_default())
}

/// `collect($items)->pluck($key)`.
fn pluck(items: &Value, key: &str) -> Vec<Value> {
    items
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item.get(key).cloned().unwrap_or(Value::Null))
        .collect()
}

/// `$collection->duplicates()`.
fn duplicates(values: &[Value]) -> Vec<Value> {
    let mut seen = HashSet::new();

    values
        .iter()
        .filter(|value| !seen.insert(value.to_string()))
        .cloned()
        .collect()
}

/// The fields of every section type's schema, as `SectionSchema::all()` hands them out.
async fn schema_fields() -> laravel::Result<Vec<(String, Value)>> {
    Ok(section_schema::all(None)
        .await?
        .into_iter()
        .flat_map(|(r#type, fields)| {
            fields
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(move |field| (r#type.clone(), field))
        })
        .collect())
}

/// `fake()->title()`.
fn fake_title() -> String {
    fake(|fake| (*fake.pick(&["Mr.", "Mrs.", "Ms.", "Miss", "Dr.", "Prof."])).to_owned())
}

/// The update payload of a static content section holding the given HTML and CSS.
async fn static_content_update(html: &str, css: &str) -> laravel::Result<Value> {
    let channel = default_channel().await?;

    let mut data = json!({
        "locale": locale(),
        "type": SectionTypeEnum::StaticContent.value(),
        "name": fake(|fake| fake.name()),
        "sort_order": "1",
        "channel_id": channel.id,
        "theme_code": channel.theme,
        "status": "on",
    });

    data[locale()] = json!({ "options": { "html": html, "css": css } });

    Ok(data)
}

/// `postJson(route('admin.appearance.sections.update', $section->id), $data)
/// ->assertRedirect(route('admin.appearance.sections.index', ['code' => $theme]))`, then the
/// section's HTML in the current locale.
async fn update_static_content(app: &Application, section: &Section, data: Value) -> laravel::Result<String> {
    let channel = default_channel().await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.update", section))
        .with_session(admin_session(&admin))
        .json(data)
        .await
        .assert_redirect_to(theme_route(
            "admin.appearance.sections.index",
            &theme_of(&channel),
            None,
        ));

    Ok(options_of(section, &locale()).await?.unwrap_or(Value::Null)["html"]
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

/// `Section::factory()->create(['type' => static_content])`.
async fn static_content_section() -> laravel::Result<Section> {
    create!(Section::factory() {
        r#type: SectionTypeEnum::StaticContent.value(),
    })
    .await
}

/// `Section::query()->where('type', $type)->count()`.
async fn count_of_type(r#type: &str) -> laravel::Result<u64> {
    Section::query().filter(Section::r#type.eq(r#type)).count().await
}

// Index

#[laravel::test]
async fn should_return_the_section_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    let response = app
        .get(theme_route(
            "admin.appearance.sections.index",
            &theme_of(&channel),
            None,
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.components.layouts.sidebar.sections", &[]));
    assert_see_text(
        &response,
        &trans("admin::app.appearance.sections.index.create-btn", &[]),
    );
    Ok(())
}

// Store

#[laravel::test]
async fn should_fail_the_validation_with_errors_when_certain_field_not_provided_when_store_the_section(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_of(&channel),
        None,
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_invalid(&["name", "type"])
    .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_fail_the_validation_with_errors_when_correct_type_not_provided_when_store_the_section(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_of(&channel),
        None,
    ))
    .with_session(admin_session(&admin))
    .json(json!({ "type": "INVALID_TYPE" }))
    .await
    .assert_invalid(&["name", "type"])
    .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_store_a_newly_created_section(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    let (r#type, name) = fake(|fake| {
        let r#type = *fake.pick(&[
            SectionTypeEnum::ProductCarousel.value(),
            SectionTypeEnum::CategoryCarousel.value(),
            SectionTypeEnum::ImageCarousel.value(),
        ]);

        (r#type, fake.name())
    });

    let response = app
        .post(theme_route(
            "admin.appearance.sections.store",
            &theme_of(&channel),
            None,
        ))
        .with_session(admin_session(&admin))
        .json(json!({ "type": r#type, "name": name }))
        .await;

    response
        .assert_ok()
        .assert_json_path("section.name", &name)
        .assert_json_path("section.type", r#type);

    assert_model_wise(
        &app,
        &[(
            "theme_sections",
            json!({
                "id": response.json()["section"]["id"],
                "type": r#type,
                "name": name,
                "channel_id": channel.id,
                "theme_code": channel.theme,
            }),
        )],
    )
    .await;
    Ok(())
}

// Update

#[laravel::test]
async fn should_fail_the_validation_with_errors_when_correct_type_not_provided_when_update_the_section(
    app: Application,
) -> laravel::Result<()> {
    let section = create!(Section::factory() {}).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.update", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_invalid(&["name", "sort_order", "type", "channel_id", "theme_code"])
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_update_the_sections(app: Application) -> laravel::Result<()> {
    let section = create!(Section::factory() {}).await?;

    let channel = default_channel().await?;

    let locale = locale();

    let mut data = json!({});

    let mut image = None;

    match SectionTypeEnum::try_from_value(&section.r#type) {
        Some(SectionTypeEnum::ProductCarousel) => {
            data[&locale] = json!({
                "options": {
                    "title": fake_title(),
                    "filters": { "sort": "name-desc", "limit": "12", "new": "1" },
                },
            });
        }
        Some(SectionTypeEnum::CategoryCarousel) => {
            data[&locale] = json!({
                "options": {
                    "title": fake_title(),
                    "filters": { "sort": "desc", "limit": "10", "parent_id": "1" },
                },
            });
        }
        Some(SectionTypeEnum::ImageCarousel) => {
            data[&locale] = json!({
                "options": [{ "title": fake_title(), "link": fake(|fake| fake.url()) }],
            });

            // `UploadedFile::fake()->image(fake()->word().'.png', 640, 480, 'png')`, sent beside the
            // fields.
            image = Some(Attachment::fake_image(
                format!("{}.png", fake(|fake| fake.word())),
                640,
                480,
            ));
        }
        Some(SectionTypeEnum::FooterLinks) => {
            data[&locale] = json!({
                "options": {
                    "column_1": [{ "url": fake(|fake| fake.url()), "title": fake_title(), "sort_order": "1" }],
                },
            });
        }
        Some(SectionTypeEnum::ServicesContent) => {
            data[&locale] = json!({
                "options": [{
                    "title": fake_title(),
                    "description": fake(|fake| fake.paragraph()),
                    "service_icon": "icon-truck",
                }],
            });
        }
        _ => {}
    }

    let name = fake(|fake| fake.name());

    data["locale"] = json!(locale);
    data["type"] = json!(section.r#type);
    data["name"] = json!(name);
    data["sort_order"] = json!("1");
    data["channel_id"] = json!(channel.id);
    data["theme_code"] = json!(channel.theme);
    data["status"] = json!("on");

    let admin = login_as_admin().await?;

    let request = app
        .post(section_route("admin.appearance.sections.update", &section))
        .with_session(admin_session(&admin));

    let response = match image {
        Some(image) => {
            request
                .header("accept", "application/json")
                .attach(&format!("{locale}[options][0][image]"), image)
                .form(form_fields(data))
                .await
        }
        None => request.json(data).await,
    };

    response.assert_redirect_to(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        None,
    ));

    assert_model_wise(
        &app,
        &[(
            "theme_sections",
            json!({ "id": section.id, "type": section.r#type, "name": name }),
        )],
    )
    .await;
    Ok(())
}

// Static Content Sanitizing

#[laravel::test]
async fn should_sanitize_malicious_script_tags_from_static_content_html_when_updating_theme(
    app: Application,
) -> laravel::Result<()> {
    let section = static_content_section().await?;

    let data = static_content_update(
        r#"<div>Safe content</div><script>alert("XSS")</script><p>More safe content</p>"#,
        "body { color: red; }",
    )
    .await?;

    let html = update_static_content(&app, &section, data).await?;

    assert!(!html.contains("<script>"));
    assert!(!html.contains(r#"alert("XSS")"#));
    assert!(html.contains("Safe content"));
    assert!(html.contains("More safe content"));
    Ok(())
}

#[laravel::test]
async fn should_sanitize_iframe_tags_from_static_content_html_when_updating_theme(
    app: Application,
) -> laravel::Result<()> {
    let section = static_content_section().await?;

    let data = static_content_update(
        r#"<div>Content</div><iframe src="https://malicious.com"></iframe><p>More content</p>"#,
        "",
    )
    .await?;

    let html = update_static_content(&app, &section, data).await?;

    assert!(!html.contains("<iframe"));
    assert!(!html.contains("malicious.com"));
    assert!(html.contains("Content"));
    assert!(html.contains("More content"));
    Ok(())
}

#[laravel::test]
async fn should_sanitize_form_tags_from_static_content_html_when_updating_theme(
    app: Application,
) -> laravel::Result<()> {
    let section = static_content_section().await?;

    let data = static_content_update(
        r#"<div>Safe content</div><form action="/submit" method="post"><input name="data"></form><p>More content</p>"#,
        "",
    )
    .await?;

    let html = update_static_content(&app, &section, data).await?;

    assert!(!html.contains("<form"));
    assert!(!html.contains("</form>"));
    assert!(html.contains("Safe content"));
    assert!(html.contains("More content"));
    Ok(())
}

#[laravel::test]
async fn should_preserve_safe_html_content_in_static_content_when_updating_theme(
    app: Application,
) -> laravel::Result<()> {
    let section = static_content_section().await?;

    let data = static_content_update(
        r#"<div class="container"><h1>Title</h1><p>Paragraph with <strong>bold</strong> and <em>italic</em> text.</p><ul><li>Item 1</li><li>Item 2</li></ul></div>"#,
        "body { color: blue; font-size: 14px; }",
    )
    .await?;

    let html = update_static_content(&app, &section, data).await?;

    for tag in ["<div", "<h1>", "<p>", "<strong>", "<em>", "<ul>", "<li>"] {
        assert!(html.contains(tag), "the HTML keeps {tag}");
    }
    Ok(())
}

#[laravel::test]
async fn should_sanitize_malicious_event_handlers_from_static_content_html_when_updating_theme(
    app: Application,
) -> laravel::Result<()> {
    let section = static_content_section().await?;

    let data = static_content_update(
        r#"<div onclick="alert('XSS')">Click me</div><img src="x" onerror="alert('XSS')">"#,
        "",
    )
    .await?;

    let html = update_static_content(&app, &section, data).await?;

    assert!(!html.contains("onclick"));
    assert!(!html.contains("onerror"));
    assert!(!html.contains("alert("));
    assert!(html.contains("Click me"));
    Ok(())
}

#[laravel::test]
async fn should_not_sanitize_html_for_non_static_content_theme_types(app: Application) -> laravel::Result<()> {
    let section = create!(Section::factory() {
        r#type: SectionTypeEnum::ProductCarousel.value(),
    })
    .await?;

    let channel = default_channel().await?;

    let name = fake(|fake| fake.name());

    let mut data = json!({
        "locale": locale(),
        "type": SectionTypeEnum::ProductCarousel.value(),
        "name": name,
        "sort_order": "1",
        "channel_id": channel.id,
        "theme_code": channel.theme,
        "status": "on",
    });

    data[locale()] = json!({
        "options": {
            "title": "Test Title",
            "filters": { "sort": "name-desc", "limit": "12", "new": "1" },
        },
    });

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.update", &section))
        .with_session(admin_session(&admin))
        .json(data)
        .await
        .assert_redirect_to(theme_route(
            "admin.appearance.sections.index",
            &theme_of(&channel),
            None,
        ));

    assert_model_wise(
        &app,
        &[(
            "theme_sections",
            json!({ "id": section.id, "type": SectionTypeEnum::ProductCarousel.value(), "name": name }),
        )],
    )
    .await;
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_the_section(app: Application) -> laravel::Result<()> {
    let section = create!(Section::factory() {}).await?;

    let admin = login_as_admin().await?;

    app.delete(section_route("admin.appearance.sections.delete", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.appearance.sections.delete-success", &[]));

    app.assert_database_missing("theme_sections", json!({ "id": section.id }))
        .await;

    app.assert_database_missing("theme_section_translations", json!({ "section_id": section.id }))
        .await;
    Ok(())
}

// Status

#[laravel::test]
async fn should_turn_a_section_off_and_back_on_again(app: Application) -> laravel::Result<()> {
    let section = create!(Section::factory() { status: true }).await?;

    let admin = login_as_admin().await?;

    let publish = theme_route(
        "admin.appearance.sections.publish",
        section.theme_code.as_deref().unwrap_or_default(),
        None,
    );

    app.post(section_route("admin.appearance.sections.status", &section))
        .with_session(admin_session(&admin))
        .json(json!({ "status": false }))
        .await
        .assert_ok()
        .assert_json_path("status", false)
        .assert_json_path("has_draft", true);

    app.post(&publish)
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    assert!(!Section::find_or_fail(section.id).await?.status);

    app.post(section_route("admin.appearance.sections.status", &section))
        .with_session(admin_session(&admin))
        .json(json!({ "status": true }))
        .await
        .assert_ok()
        .assert_json_path("status", true);

    app.post(&publish)
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    assert!(Section::find_or_fail(section.id).await?.status);
    Ok(())
}

// Channel Scope

#[laravel::test]
async fn should_take_the_channel_and_theme_of_the_editor_rather_than_the_request_when_creating(
    app: Application,
) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let admin = login_as_admin().await?;

    let name = "Scoped Section";

    let response = app
        .post(theme_route(
            "admin.appearance.sections.store",
            &theme_of(&channel),
            None,
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": name,
            "type": SectionTypeEnum::ProductCarousel.value(),
            "channel_id": 999999,
            "theme_code": "not-a-theme",
        }))
        .await;

    response.assert_ok();

    let id = response.json()["section"]["id"].as_u64().unwrap_or_default() as u32;

    let section = Section::find_or_fail(id).await?;

    assert_eq!(section.name, name);
    assert_eq!(section.channel_id, channel.id);
    assert_eq!(section.theme_code, channel.theme);
    Ok(())
}

#[laravel::test]
async fn should_scope_the_listing_to_the_requested_channel(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let other = create!(Channel::factory() { theme: channel.theme.clone() }).await?;

    let section = create!(Section::factory() { name: "Only On This Channel" }).await?;

    let admin = login_as_admin().await?;

    app.get(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        Some(&channel.code),
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see(&section.name);

    app.get(theme_route(
        "admin.appearance.sections.index",
        &theme_of(&channel),
        Some(&other.code),
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_dont_see(&section.name);
    Ok(())
}

// Retired Routes

#[laravel::test]
async fn should_no_longer_expose_the_mass_action_endpoints(_app: Application) -> laravel::Result<()> {
    assert!(!routes::has("admin.appearance.sections.mass_update"));
    assert!(!routes::has("admin.appearance.sections.mass_delete"));
    assert!(!routes::has("admin.appearance.sections.edit"));
    Ok(())
}

// Duplicate

#[laravel::test]
async fn should_place_a_duplicate_directly_below_its_original(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let mut made = Vec::new();

    for (index, name) in ["First", "Second", "Third"].into_iter().enumerate() {
        made.push(
            create!(Section::factory() {
                name: name,
                sort_order: index as i32 + 1,
                channel_id: channel.id,
                theme_code: channel.theme.clone(),
            })
            .await?,
        );
    }

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.duplicate", &made[1]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    let mut ids: Vec<u32> = made.iter().map(|section| section.id).collect();

    let max: Option<u32> = Section::query().max(Section::id).await?;

    ids.extend(max);

    let order: Vec<String> = Section::query()
        .filter(Section::channel_id.eq(channel.id))
        .filter(Section::theme_code.eq(channel.theme.clone()))
        .order_by(Section::sort_order)
        .get()
        .await?
        .into_iter()
        .filter(|section| ids.contains(&section.id))
        .map(|section| section.name)
        .collect();

    assert_eq!(
        order,
        vec![
            "First".to_owned(),
            "Second".to_owned(),
            format!(
                "Second {}",
                trans("admin::app.appearance.sections.index.copy-suffix", &[])
            ),
            "Third".to_owned(),
        ]
    );
    Ok(())
}

// Field Schema

#[laravel::test]
async fn should_label_every_schema_field_with_something_other_than_the_page_heading(
    _app: Application,
) -> laravel::Result<()> {
    fn walk(fields: &[Value], suspect: &mut Vec<String>, heading: &str) {
        for field in fields {
            let mut labels = vec![field["label"].as_str().unwrap_or_default().to_owned()];

            for key in field["keys"].as_array().into_iter().flatten() {
                labels.push(key["label"].as_str().unwrap_or_default().to_owned());
            }

            for label in labels {
                if label.is_empty() || label == heading || label.contains("admin::app") {
                    suspect.push(format!("{} => {label}", field["key"].as_str().unwrap_or("?")));
                }
            }

            walk(
                field["fields"].as_array().map(Vec::as_slice).unwrap_or_default(),
                suspect,
                heading,
            );
        }
    }

    let heading = trans("admin::app.appearance.sections.edit.title", &[]);

    let mut suspect = Vec::new();

    for fields in section_schema::all(None).await?.values() {
        walk(
            fields.as_array().map(Vec::as_slice).unwrap_or_default(),
            &mut suspect,
            &heading,
        );
    }

    assert_eq!(suspect, Vec::<String>::new());
    Ok(())
}

#[laravel::test]
async fn should_offer_each_filter_only_once_so_a_stored_filter_cannot_be_overwritten(
    _app: Application,
) -> laravel::Result<()> {
    for (r#type, field) in schema_fields().await? {
        if field["type"] != json!(section_schema::FILTERS) {
            continue;
        }

        let keys = pluck(&field["keys"], "value");

        assert!(duplicates(&keys).is_empty(), "{type} lists a filter key twice");
        assert!(!keys.is_empty());
    }
    Ok(())
}

#[laravel::test]
async fn should_offer_the_same_limits_to_both_carousels(_app: Application) -> laravel::Result<()> {
    let product = section_filter_key(SectionTypeEnum::ProductCarousel.value(), "limit").await?;

    let category = section_filter_key(SectionTypeEnum::CategoryCarousel.value(), "limit").await?;

    assert_eq!(category["options"], product["options"]);
    assert!(
        category["options"]
            .as_array()
            .is_some_and(|options| !options.is_empty())
    );
    Ok(())
}

#[laravel::test]
async fn should_decide_a_filter_control_by_its_options_alone(_app: Application) -> laravel::Result<()> {
    for (r#type, field) in schema_fields().await? {
        for key in field["keys"].as_array().into_iter().flatten() {
            assert!(
                key.get("searchable").is_none() && key.get("input").is_none(),
                "{type} still flags a control"
            );
        }
    }
    Ok(())
}

#[laravel::test]
async fn should_not_ask_for_a_sort_order_where_the_rows_are_dragged_instead(_app: Application) -> laravel::Result<()> {
    for (r#type, field) in schema_fields().await? {
        let keys = pluck(&field["fields"], "key");

        assert!(
            !keys.contains(&json!("sort_order")),
            "{type} still asks for a sort order"
        );
    }
    Ok(())
}

// Channel Scope

#[laravel::test]
async fn should_hand_the_editor_a_store_url_carrying_the_channel_being_edited(app: Application) -> laravel::Result<()> {
    let other = create!(Channel::factory() { theme: default_channel().await?.theme }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(theme_route(
            "admin.appearance.sections.index",
            &theme_of(&other),
            Some(&other.code),
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    super::assert_editor_scoped(&response, &theme_of(&other), &other.code);
    Ok(())
}

#[laravel::test]
async fn should_create_a_section_against_the_channel_the_editor_is_scoped_to(app: Application) -> laravel::Result<()> {
    let other = create!(Channel::factory() { theme: default_channel().await?.theme }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(theme_route(
            "admin.appearance.sections.store",
            &theme_of(&other),
            Some(&other.code),
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Belongs To The Other Channel",
            "type": SectionTypeEnum::FooterLinks.value(),
        }))
        .await;

    response.assert_ok();

    let id = response.json()["section"]["id"].as_u64().unwrap_or_default() as u32;

    assert_eq!(Section::find_or_fail(id).await?.channel_id, other.id);
    Ok(())
}

// Footer Rules

#[laravel::test]
async fn should_still_allow_a_footer_links_section_on_a_channel_that_has_none(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    create!(Section::factory() {
        r#type: SectionTypeEnum::FooterLinks.value(),
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
    })
    .await?;

    let other = create!(Channel::factory() { theme: channel.theme.clone() }).await?;

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_of(&other),
        Some(&other.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Footer For The Other Channel",
        "type": SectionTypeEnum::FooterLinks.value(),
    }))
    .await
    .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_place_a_new_section_above_the_pinned_footer(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let footer = create!(Section::factory() {
        r#type: SectionTypeEnum::FooterLinks.value(),
        status: true,
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(theme_route(
            "admin.appearance.sections.store",
            &theme_of(&channel),
            Some(&channel.code),
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Added After The Footer Existed",
            "type": SectionTypeEnum::ProductCarousel.value(),
        }))
        .await;

    response.assert_ok();

    let id = response.json()["section"]["id"].as_u64().unwrap_or_default() as u32;

    let created = Section::find_or_fail(id).await?;

    assert!(created.sort_order < Section::find_or_fail(footer.id).await?.sort_order);
    Ok(())
}

// Field Schema

#[laravel::test]
async fn should_offer_categories_to_search_rather_than_an_id_to_type(_app: Application) -> laravel::Result<()> {
    let category_id = section_filter_key(SectionTypeEnum::ProductCarousel.value(), "category_id").await?;

    assert!(
        category_id["options"]
            .as_array()
            .is_some_and(|options| !options.is_empty())
    );

    let labels = pluck(&category_id["options"], "label");

    assert!(labels.iter().all(|label| label != &json!("")));
    assert!(duplicates(&labels).is_empty());
    Ok(())
}

#[laravel::test]
async fn should_label_every_category_a_filter_can_hold_so_none_falls_back_to_a_bare_id(
    _app: Application,
) -> laravel::Result<()> {
    let options = section_filter_key(SectionTypeEnum::CategoryCarousel.value(), "parent_id").await?["options"].clone();

    let mut offered: Vec<String> = pluck(&options, "value")
        .into_iter()
        .map(|value| match value {
            Value::String(value) => value,
            value => value.to_string(),
        })
        .collect();

    let ids: Vec<u32> = Category::query().pluck(Category::id).await?;

    let mut all: Vec<String> = ids.into_iter().map(|id: u32| id.to_string()).collect();

    offered.sort();
    all.sort();

    assert_eq!(offered, all);
    Ok(())
}

#[laravel::test]
async fn should_let_several_categories_be_picked_for_the_category_carousel_parent(
    _app: Application,
) -> laravel::Result<()> {
    let parent_id = section_filter_key(SectionTypeEnum::CategoryCarousel.value(), "parent_id").await?;

    assert_eq!(parent_id["multiple"], json!(true));
    assert!(
        parent_id["options"]
            .as_array()
            .is_some_and(|options| !options.is_empty())
    );
    Ok(())
}

#[laravel::test]
async fn should_offer_the_same_categories_to_both_carousels(_app: Application) -> laravel::Result<()> {
    let product = section_filter_key(SectionTypeEnum::ProductCarousel.value(), "category_id").await?;

    let category = section_filter_key(SectionTypeEnum::CategoryCarousel.value(), "parent_id").await?;

    assert_eq!(product["options"], category["options"]);
    Ok(())
}

// Footer Rules

/// The three ways a second singleton section is reached: `created`, `copied` and `switched`.
async fn refuse_a_second_singleton(
    app: &Application,
    channel: &Channel,
    theme: &str,
    (singleton, other): (&Section, &Section),
    r#type: &str,
    created_name: &str,
    path: &str,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let request = match path {
        "created" => app
            .post(theme_route(
                "admin.appearance.sections.store",
                theme,
                Some(&channel.code),
            ))
            .json(json!({ "name": created_name, "type": r#type })),
        "copied" => app
            .post(section_route("admin.appearance.sections.duplicate", singleton))
            .json(json!({})),
        "switched" => app
            .post(section_route("admin.appearance.sections.update", other))
            .json(json!({
                "name": "Hijacked",
                "type": r#type,
                "sort_order": 1,
                "channel_id": channel.id,
                "theme_code": theme,
            })),
        _ => unreachable!("no such path"),
    };

    request
        .with_session(admin_session(&admin))
        .await
        .assert_invalid(&["type"]);
    Ok(())
}

/// `it('should refuse a second footer however it is reached')`.
async fn refuse_a_second_footer_however_it_is_reached(app: Application, path: &str) -> laravel::Result<()> {
    let channel = channel_without_footer().await?;

    let theme = theme_or_default(&channel);

    let footer = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::FooterLinks.value(),
    })
    .await?;

    let other = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::StaticContent.value(),
    })
    .await?;

    refuse_a_second_singleton(
        &app,
        &channel,
        &theme,
        (&footer, &other),
        SectionTypeEnum::FooterLinks.value(),
        "Second Footer",
        path,
    )
    .await?;

    assert_eq!(count_of_type(SectionTypeEnum::FooterLinks.value()).await?, 1);
    Ok(())
}

macro_rules! refuse_a_second_footer_however_it_is_reached {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                refuse_a_second_footer_however_it_is_reached(app, $path).await
            }
        )+
    };
}

refuse_a_second_footer_however_it_is_reached! {
    should_refuse_a_second_footer_however_it_is_reached__created => "created",
    should_refuse_a_second_footer_however_it_is_reached__copied => "copied",
    should_refuse_a_second_footer_however_it_is_reached__switched => "switched",
}

#[laravel::test]
async fn should_still_allow_the_footer_a_channel_is_entitled_to(app: Application) -> laravel::Result<()> {
    let channel = channel_without_footer().await?;

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_or_default(&channel),
        Some(&channel.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "The Footer",
        "type": SectionTypeEnum::FooterLinks.value(),
    }))
    .await
    .assert_ok();

    assert_eq!(count_of_type(SectionTypeEnum::FooterLinks.value()).await?, 1);
    Ok(())
}

#[laravel::test]
async fn should_let_the_footer_it_already_has_be_edited(app: Application) -> laravel::Result<()> {
    let channel = channel_without_footer().await?;

    let theme = theme_or_default(&channel);

    let footer = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::FooterLinks.value(),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.update", &footer))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Renamed Footer",
            "type": SectionTypeEnum::FooterLinks.value(),
            "sort_order": 9,
            "channel_id": channel.id,
            "theme_code": theme,
        }))
        .await
        .assert_redirect();

    app.assert_database_has("theme_sections", json!({ "id": footer.id, "name": "Renamed Footer" }))
        .await;
    Ok(())
}

// Services Rules

/// `it('should refuse a second services section however it is reached')`.
async fn refuse_a_second_services_section_however_it_is_reached(app: Application, path: &str) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let theme = theme_or_default(&channel);

    delete_sections_of_type(SectionTypeEnum::ServicesContent.value()).await?;

    let services = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::ServicesContent.value(),
    })
    .await?;

    let other = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::StaticContent.value(),
    })
    .await?;

    refuse_a_second_singleton(
        &app,
        &channel,
        &theme,
        (&services, &other),
        SectionTypeEnum::ServicesContent.value(),
        "Second Promises",
        path,
    )
    .await?;

    assert_eq!(count_of_type(SectionTypeEnum::ServicesContent.value()).await?, 1);
    Ok(())
}

macro_rules! refuse_a_second_services_section_however_it_is_reached {
    ($($name:ident => $path:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                refuse_a_second_services_section_however_it_is_reached(app, $path).await
            }
        )+
    };
}

refuse_a_second_services_section_however_it_is_reached! {
    should_refuse_a_second_services_section_however_it_is_reached__created => "created",
    should_refuse_a_second_services_section_however_it_is_reached__copied => "copied",
    should_refuse_a_second_services_section_however_it_is_reached__switched => "switched",
}

#[laravel::test]
async fn should_let_a_channel_that_already_holds_two_services_sections_edit_either_of_them(
    app: Application,
) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let theme = theme_or_default(&channel);

    let mut sections = Vec::new();

    for name in ["First Promises", "Second Promises"] {
        sections.push(
            create!(Section::factory() {
                name: name,
                channel_id: channel.id,
                theme_code: Some(theme.clone()),
                r#type: SectionTypeEnum::ServicesContent.value(),
            })
            .await?,
        );
    }

    let admin = login_as_admin().await?;

    for section in sections {
        let name = format!("{} Renamed", section.name);

        app.post(section_route("admin.appearance.sections.update", &section))
            .with_session(admin_session(&admin))
            .json(json!({
                "name": name,
                "type": SectionTypeEnum::ServicesContent.value(),
                "sort_order": section.sort_order,
                "channel_id": channel.id,
                "theme_code": theme,
            }))
            .await
            .assert_redirect();

        app.assert_database_has("theme_sections", json!({ "id": section.id, "name": name }))
            .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_still_refuse_a_section_switched_to_the_services_type_on_a_channel_that_has_one(
    app: Application,
) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let theme = theme_or_default(&channel);

    create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::ServicesContent.value(),
    })
    .await?;

    let other = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme.clone()),
        r#type: SectionTypeEnum::StaticContent.value(),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.update", &other))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Hijacked",
            "type": SectionTypeEnum::ServicesContent.value(),
            "sort_order": 1,
            "channel_id": channel.id,
            "theme_code": theme,
        }))
        .await
        .assert_invalid(&["type"]);
    Ok(())
}
