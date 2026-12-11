//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionDraftTest.php`.

use app::events::{
    SectionCreated, SectionCreating, SectionDraftDiscarded, SectionDraftDiscarding, SectionDraftSaved,
    SectionDraftSaving, SectionMediaUploaded, SectionMediaUploading, SectionReordered, SectionReordering,
    SectionUpdated, SectionUpdating,
};
use app::http::middleware::preview::CHANNEL_PARAMETER;
use app::models::core::Channel;
use app::models::theme::Section;
use app::models::user::Admin;
use app::support::core::config;
use app::support::routes::Param;
use app::theme::{SectionTypeEnum, sections};

use laravel::event;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

use super::{
    default_channel, draft_options_of, fake_default_disk, fresh, locale, options_of, section_marks, section_route,
    set_draft_options, set_options, theme_route,
};
use crate::support::{
    ScreenAssertions, admin_session, login_as_admin, login_as_admin_with_permissions, page_text, route, route_with,
};

/// The attributes `makeSection($attributes)` overrides.
#[derive(Default)]
struct SectionAttributes {
    name: Option<&'static str>,
    r#type: Option<&'static str>,
    sort_order: Option<i32>,
    channel: Option<Channel>,
}

/// `makeSection($attributes)`: a live section on the default channel with published options.
async fn make_section(attributes: SectionAttributes) -> laravel::Result<Section> {
    let channel = match attributes.channel {
        Some(channel) => channel,
        None => default_channel().await?,
    };

    let theme_code = channel
        .theme
        .clone()
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned());

    let section = create!(Section::factory() {
        channel_id: channel.id,
        theme_code: Some(theme_code),
        r#type: attributes.r#type.unwrap_or(SectionTypeEnum::StaticContent.value()),
        status: true,
    })
    .await?;

    let mut section = section;

    if let Some(name) = attributes.name {
        update!(section { name: name }).await?;
    }

    if let Some(sort_order) = attributes.sort_order {
        update!(section { sort_order: sort_order }).await?;
    }

    set_options(&section, &locale(), json!({ "html": "<p>published</p>" })).await?;

    fresh(&section).await
}

/// `makeSection()` with no overrides.
async fn a_section() -> laravel::Result<Section> {
    make_section(SectionAttributes::default()).await
}

/// `themeCode($section)`: the theme a section belongs to.
async fn theme_code(section: Option<&Section>) -> laravel::Result<String> {
    if let Some(theme) = section
        .and_then(|section| section.theme_code.clone())
        .filter(|theme| !theme.is_empty())
    {
        return Ok(theme);
    }

    Ok(default_channel()
        .await?
        .theme
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned()))
}

/// `publishDrafts($section)`.
async fn publish_drafts(app: &Application, admin: &Admin, section: Option<&Section>) -> laravel::Result<TestResponse> {
    Ok(app
        .post(theme_route(
            "admin.appearance.sections.publish",
            &theme_code(section).await?,
            None,
        ))
        .with_session(admin_session(admin))
        .json(json!({}))
        .await)
}

/// `discardDrafts($section)`.
async fn discard_drafts(app: &Application, admin: &Admin, section: Option<&Section>) -> laravel::Result<TestResponse> {
    Ok(app
        .post(theme_route(
            "admin.appearance.sections.discard",
            &theme_code(section).await?,
            None,
        ))
        .with_session(admin_session(admin))
        .json(json!({}))
        .await)
}

/// `postJson(route('admin.appearance.sections.draft', $section->id), ['options' => $options])`.
async fn save_draft(app: &Application, admin: &Admin, section: &Section, options: Value) -> TestResponse {
    app.post(section_route("admin.appearance.sections.draft", section))
        .with_session(admin_session(admin))
        .json(json!({ "options": options }))
        .await
}

/// `postJson(route('admin.appearance.sections.reorder'), ['sections' => $ids])`.
async fn reorder(app: &Application, admin: &Admin, ids: &[u32]) -> TestResponse {
    app.post(route("admin.appearance.sections.reorder"))
        .with_session(admin_session(admin))
        .json(json!({ "sections": ids }))
        .await
}

/// `postJson(route('admin.appearance.sections.status', $section->id), ['status' => $status])`.
async fn set_status(app: &Application, admin: &Admin, section: &Section, status: bool) -> TestResponse {
    app.post(section_route("admin.appearance.sections.status", section))
        .with_session(admin_session(admin))
        .json(json!({ "status": status }))
        .await
}

/// `UploadedFile::fake()->image($name, 40, 40)`: a PNG sent under the given name.
fn fake_image(name: &str) -> Attachment {
    Attachment::fake_image("image.png", 40, 40).named(name)
}

/// `postJson(route('admin.appearance.sections.media', $section->id), ['file' => $file])`.
async fn upload(app: &Application, admin: &Admin, section: &Section, file: Attachment) -> TestResponse {
    app.post(section_route("admin.appearance.sections.media", section))
        .with_session(admin_session(admin))
        .header("accept", "application/json")
        .attach("file", file)
        .await
}

/// An upload's `path`.
fn path_of(response: &TestResponse) -> String {
    response.json()["path"].as_str().unwrap_or_default().to_owned()
}

/// `$response->json('section.id')`.
fn section_id_of(response: &TestResponse) -> u32 {
    response.json()["section"]["id"].as_u64().unwrap_or_default() as u32
}

/// `postJson(route('admin.appearance.sections.draft', ...), ['options' => ['images' => [...]]])`.
async fn draft_image(app: &Application, admin: &Admin, section: &Section, image: &str, title: &str) {
    save_draft(
        app,
        admin,
        section,
        json!({ "images": [{ "image": image, "link": "", "title": title }] }),
    )
    .await
    .assert_ok();
}

// Drafts

#[laravel::test]
async fn should_hold_an_edit_as_a_draft_without_touching_what_the_storefront_renders(
    app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let published = options_of(&section, &locale()).await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>draft copy</p>" }))
        .await
        .assert_ok()
        .assert_json_path("has_draft", true);

    assert_eq!(
        draft_options_of(&section, &locale()).await?,
        Some(json!({ "html": "<p>draft copy</p>" }))
    );

    assert_eq!(options_of(&section, &locale()).await?, published);
    Ok(())
}

#[laravel::test]
async fn should_promote_a_draft_to_the_published_options(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>ready</p>" }))
        .await
        .assert_ok();

    publish_drafts(&app, &admin, Some(&section))
        .await?
        .assert_ok()
        .assert_json_path("published", 1);

    assert_eq!(
        options_of(&section, &locale()).await?,
        Some(json!({ "html": "<p>ready</p>" }))
    );

    assert_eq!(draft_options_of(&section, &locale()).await?, None);
    Ok(())
}

#[laravel::test]
async fn should_throw_a_draft_away_on_discard_leaving_the_published_options_alone(
    app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let published = options_of(&section, &locale()).await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>regret</p>" }))
        .await
        .assert_ok();

    discard_drafts(&app, &admin, Some(&section))
        .await?
        .assert_ok()
        .assert_json_path("discarded", 1);

    assert_eq!(draft_options_of(&section, &locale()).await?, None);

    assert_eq!(options_of(&section, &locale()).await?, published);
    Ok(())
}

#[laravel::test]
async fn should_publish_every_locale_of_a_section_not_only_the_one_being_edited(
    _app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    set_draft_options(&section, "en", json!({ "html": "en draft" })).await?;

    set_draft_options(&section, "fr", json!({ "html": "fr draft" })).await?;

    sections::publish_draft(section.id).await?;

    assert_eq!(options_of(&section, "en").await?, Some(json!({ "html": "en draft" })));

    assert_eq!(options_of(&section, "fr").await?, Some(json!({ "html": "fr draft" })));

    assert_eq!(draft_options_of(&section, "fr").await?, None);
    Ok(())
}

#[laravel::test]
async fn should_point_the_publish_and_discard_actions_at_the_channel_the_editor_is_scoped_to(
    app: Application,
) -> laravel::Result<()> {
    let other = create!(Channel::factory() { theme: default_channel().await?.theme }).await?;

    let theme = other.theme.clone().unwrap_or_default();

    let admin = login_as_admin().await?;

    let response = app
        .get(theme_route(
            "admin.appearance.sections.index",
            &theme,
            Some(&other.code),
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let content = page_text(&response);

    for action in ["publish", "discard"] {
        let url = theme_route(
            &format!("admin.appearance.sections.{action}"),
            &theme,
            Some(&other.code),
        );

        assert!(content.contains(&url), "the editor links {url}");
    }
    Ok(())
}

#[laravel::test]
async fn should_publish_the_drafts_of_the_channel_the_editor_is_scoped_to_leaving_another_channel_pending(
    app: Application,
) -> laravel::Result<()> {
    let current = default_channel().await?;

    let other = create!(Channel::factory() { theme: current.theme.clone() }).await?;

    let mut made = Vec::new();

    for channel in [current.clone(), other.clone()] {
        let section = make_section(SectionAttributes {
            channel: Some(channel),
            ..SectionAttributes::default()
        })
        .await?;

        set_draft_options(&section, &locale(), json!({ "html": "<p>draft copy</p>" })).await?;

        made.push(fresh(&section).await?);
    }

    let (current_section, other_section) = (&made[0], &made[1]);

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.publish",
        &theme_code(Some(other_section)).await?,
        None,
    ))
    .with_session(admin_session(&admin))
    .json(json!({ "channel": other.code }))
    .await
    .assert_ok();

    assert_eq!(draft_options_of(other_section, &locale()).await?, None);

    assert_eq!(
        draft_options_of(current_section, &locale()).await?,
        Some(json!({ "html": "<p>draft copy</p>" }))
    );
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_section_to_its_draft_for_the_preview(_app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let section = a_section().await?;

    set_draft_options(&section, &locale(), json!({ "html": "<p>only in preview</p>" })).await?;

    let preview =
        sections::get_drafted_for_preview(channel.id, section.theme_code.as_deref().unwrap_or_default(), &locale())
            .await?;

    let previewed = preview
        .into_iter()
        .find(|(previewed, _)| previewed.id == section.id)
        .map(|(_, translation)| translation);

    assert_eq!(
        previewed.and_then(|translation| translation.options),
        Some(json!({ "html": "<p>only in preview</p>" }))
    );
    Ok(())
}

// Preview Access

#[laravel::test]
async fn should_keep_the_preview_off_limits_to_guests(app: Application) -> laravel::Result<()> {
    app.get(route("shop.appearance.preview")).await.assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn should_keep_the_preview_off_limits_to_an_admin_who_cannot_edit_sections(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin_with_permissions(&["sales", "sales.orders"]).await?;

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn should_open_the_preview_to_an_admin_who_may_edit_sections(app: Application) -> laravel::Result<()> {
    a_section().await?;

    let admin = login_as_admin_with_permissions(&["appearance", "appearance.sections"]).await?;

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_render_the_preview_for_a_signed_in_admin(app: Application) -> laravel::Result<()> {
    a_section().await?;

    let admin = login_as_admin().await?;

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

// Duplicating

#[laravel::test]
async fn should_copy_a_section_including_its_translated_options(app: Application) -> laravel::Result<()> {
    let section = make_section(SectionAttributes {
        name: Some("Hero"),
        ..SectionAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.duplicate", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    let copy = Section::query()
        .filter(Section::id.ne(section.id))
        .order_by(Section::id.desc())
        .first()
        .await?
        .expect("the copy is stored");

    assert!(copy.name.contains("Hero"));

    assert_eq!(
        options_of(&copy, &locale()).await?,
        options_of(&section, &locale()).await?
    );
    Ok(())
}

#[laravel::test]
async fn should_copy_a_section_as_a_pending_change_rather_than_straight_onto_the_storefront(
    app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let response = app
        .post(section_route("admin.appearance.sections.duplicate", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok().assert_json_path("section.has_draft", true);

    let copy = Section::find_or_fail(section_id_of(&response)).await?;

    assert!(!copy.status);
    assert_eq!(copy.draft_status, Some(true));
    assert_eq!(copy.draft_sort_order, None);

    let theme = copy.theme_code.clone().unwrap_or_default();

    let renderable: Vec<u32> = sections::get_renderable(copy.channel_id, &theme)
        .await?
        .iter()
        .map(|section| section.id)
        .collect();

    assert!(!renderable.contains(&copy.id));

    publish_drafts(&app, &admin, Some(&copy)).await?.assert_ok();

    assert!(fresh(&copy).await?.status);

    let renderable: Vec<u32> = sections::get_renderable(copy.channel_id, &theme)
        .await?
        .iter()
        .map(|section| section.id)
        .collect();

    assert!(renderable.contains(&copy.id));
    Ok(())
}

// Reordering

#[laravel::test]
async fn should_renumber_sections_when_the_list_is_reordered(app: Application) -> laravel::Result<()> {
    let first = make_section(SectionAttributes {
        sort_order: Some(1),
        ..SectionAttributes::default()
    })
    .await?;

    let second = make_section(SectionAttributes {
        sort_order: Some(2),
        ..SectionAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[second.id, first.id]).await.assert_ok();

    assert_eq!(fresh(&second).await?.draft_sort_order, Some(1));

    assert_eq!(fresh(&first).await?.draft_sort_order, Some(2));

    publish_drafts(&app, &admin, Some(&second)).await?.assert_ok();

    assert_eq!(fresh(&second).await?.sort_order, 1);

    assert_eq!(fresh(&first).await?.sort_order, 2);
    Ok(())
}

/// A live section of a type on the default channel, as the factory makes it.
async fn live_section_of_type(r#type: &str) -> laravel::Result<Section> {
    let channel = default_channel().await?;

    create!(Section::factory() {
        r#type: r#type,
        status: true,
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
    })
    .await
}

#[laravel::test]
async fn should_keep_a_pinned_footer_at_the_end_whatever_order_is_sent(app: Application) -> laravel::Result<()> {
    let footer = live_section_of_type(SectionTypeEnum::FooterLinks.value()).await?;

    let other = live_section_of_type(SectionTypeEnum::ProductCarousel.value()).await?;

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[footer.id, other.id]).await.assert_ok();

    assert!(fresh(&footer).await?.draft_sort_order > fresh(&other).await?.draft_sort_order);
    Ok(())
}

#[laravel::test]
async fn should_keep_a_services_section_at_the_end_too_as_the_layout_draws_it_at_a_fixed_place(
    app: Application,
) -> laravel::Result<()> {
    let services = live_section_of_type(SectionTypeEnum::ServicesContent.value()).await?;

    let other = live_section_of_type(SectionTypeEnum::ProductCarousel.value()).await?;

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[services.id, other.id]).await.assert_ok();

    assert!(fresh(&services).await?.draft_sort_order > fresh(&other).await?.draft_sort_order);
    Ok(())
}

// Draft Validation

#[laravel::test]
async fn should_reject_a_draft_with_no_options(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable();
    Ok(())
}

// Editor

#[laravel::test]
async fn should_render_the_split_editor_when_scoped_to_a_theme(app: Application) -> laravel::Result<()> {
    let section = make_section(SectionAttributes {
        name: Some("Hero Banner"),
        ..SectionAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(theme_route(
        "admin.appearance.sections.index",
        section.theme_code.as_deref().unwrap_or_default(),
        None,
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_screen_shows("v-section-editor")
    .assert_screen_shows("Hero Banner")
    .assert_screen_shows(&route("shop.appearance.preview"));
    Ok(())
}

#[laravel::test]
async fn should_flag_a_section_that_has_unpublished_edits_in_the_editor_list(app: Application) -> laravel::Result<()> {
    let section = make_section(SectionAttributes {
        name: Some("Pending Hero"),
        ..SectionAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>pending</p>" }))
        .await
        .assert_ok();

    app.get(theme_route(
        "admin.appearance.sections.index",
        section.theme_code.as_deref().unwrap_or_default(),
        None,
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see_html(r#""has_draft":true"#);
    Ok(())
}

#[laravel::test]
async fn should_hand_the_drawer_a_schema_and_the_published_options(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(section_route("admin.appearance.sections.fields", &section))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();

    let json = response.json();

    assert!(
        json["schema"].as_array().is_some_and(|schema| !schema.is_empty())
            || json["schema"].as_object().is_some_and(|schema| !schema.is_empty())
    );

    assert_eq!(json["options"], json!({ "html": "<p>published</p>" }));
    Ok(())
}

#[laravel::test]
async fn should_hand_the_drawer_the_draft_once_one_exists(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>in progress</p>" }))
        .await
        .assert_ok();

    app.get(section_route("admin.appearance.sections.fields", &section))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("options.html", "<p>in progress</p>");
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_store_an_uploaded_image_and_return_its_path(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let response = upload(&app, &admin, &section, fake_image("slide.jpg")).await;

    response.assert_ok();

    let path = path_of(&response);

    assert!(path.starts_with(&format!(
        "themes/{}/sections/{}/",
        section.theme_code.as_deref().unwrap_or_default(),
        section.id
    )));
    assert!(path.ends_with(".webp"));
    assert_eq!(response.json()["type"], json!("image"));

    disk.assert_exists(&path).await;
    Ok(())
}

#[laravel::test]
async fn should_store_an_uploaded_video_as_it_was_given_rather_than_as_an_image(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let response = upload(
        &app,
        &admin,
        &section,
        Attachment::fake("clip.mp4", 128).mime("video/mp4"),
    )
    .await;

    response.assert_ok();

    let path = path_of(&response);

    assert!(path.ends_with(".mp4"));
    assert_eq!(response.json()["type"], json!("video"));

    disk.assert_exists(&path).await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_file_that_is_neither_an_image_nor_a_video(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    upload(
        &app,
        &admin,
        &section,
        Attachment::fake("payload.php", 8).mime("text/x-php"),
    )
    .await
    .assert_invalid(&["file"]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_media_upload_that_carries_no_file_at_all(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.media", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["file"]);
    Ok(())
}

#[laravel::test]
async fn should_file_an_upload_under_the_theme_the_section_belongs_to(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let response = upload(&app, &admin, &section, fake_image("slide.jpg")).await;

    response.assert_ok();

    assert!(path_of(&response).starts_with(&format!(
        "themes/{}/sections/{}/",
        section.theme_code.as_deref().unwrap_or_default(),
        section.id
    )));
    Ok(())
}

#[laravel::test]
async fn should_clear_a_section_media_directory_when_the_section_is_deleted(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let path = path_of(&upload(&app, &admin, &section, fake_image("slide.jpg")).await);

    disk.assert_exists(&path).await;

    app.delete(section_route("admin.appearance.sections.delete", &section))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    disk.assert_missing(&path).await;
    Ok(())
}

// Framing

#[laravel::test]
async fn should_let_the_preview_be_framed_by_the_admin(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    assert_eq!(response.header("X-Frame-Options"), None);

    assert!(
        response
            .header("Content-Security-Policy")
            .unwrap_or_default()
            .contains("frame-ancestors 'self'")
    );
    Ok(())
}

#[laravel::test]
async fn should_keep_every_other_page_unframable(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    for url in [route("admin.dashboard.index"), route("shop.home.index")] {
        let response = app.get(&url).with_session(admin_session(&admin)).await;

        assert_eq!(response.header("X-Frame-Options"), Some("DENY"), "{url} is unframable");
    }
    Ok(())
}

#[laravel::test]
async fn should_not_let_a_visitor_turn_framing_on_from_outside_the_application(
    app: Application,
) -> laravel::Result<()> {
    for uri in ["/?framable=1", "/?framable=true", "/?attributes[framable]=1"] {
        let response = app.get(uri).await;

        assert_eq!(
            response.header("X-Frame-Options"),
            Some("DENY"),
            "{uri} made the storefront framable"
        );
    }

    for (header, value) in [("X-Framable", "1"), ("framable", "1")] {
        let response = app.get("/").header(header, value).await;

        assert_eq!(
            response.header("X-Frame-Options"),
            Some("DENY"),
            "{header} made the storefront framable"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_only_mark_the_preview_framable_never_a_sibling_storefront_page(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();

    let response = app
        .get(route("shop.home.index"))
        .with_session(admin_session(&admin))
        .await;

    assert_eq!(response.header("X-Frame-Options"), Some("DENY"));
    Ok(())
}

#[laravel::test]
async fn should_stop_the_preview_navigating_itself_onto_a_page_that_cannot_be_framed(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("shop.home.index"))
        .with_session(admin_session(&admin))
        .await;

    assert_eq!(response.header("X-Frame-Options"), Some("DENY"));

    app.get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html("navigation?.addEventListener('navigate'")
        .assert_see_html("event.target.closest('a')")
        .assert_see_html("addEventListener('submit'");
    Ok(())
}

// Preview Rendering

#[laravel::test]
async fn should_mark_each_section_in_the_preview_exactly_once(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let ids = section_marks(&response.text());

    assert!(!ids.is_empty());

    let mut seen = std::collections::HashSet::new();

    let repeated: Vec<&String> = ids.iter().filter(|id| !seen.insert(*id)).collect();

    assert!(repeated.is_empty(), "sections marked more than once: {repeated:?}");
    Ok(())
}

#[laravel::test]
async fn should_preview_a_channel_with_its_own_sections_not_another_channel_ones(
    app: Application,
) -> laravel::Result<()> {
    let current = default_channel().await?;

    let other = create!(Channel::factory() { theme: current.theme.clone() }).await?;

    live_section_of_type(SectionTypeEnum::FooterLinks.value()).await?;

    let admin = login_as_admin().await?;

    let mut marks_in = Vec::new();

    for code in [&other.code, &current.code] {
        let response = app
            .get(route_with(
                "shop.appearance.preview",
                vec![Param::Named(CHANNEL_PARAMETER.to_owned(), code.clone())],
            ))
            .with_session(admin_session(&admin))
            .await;

        response.assert_ok();

        let mut marks = section_marks(&response.text());

        marks.dedup();

        marks_in.push(marks);
    }

    assert!(marks_in[0].is_empty());
    assert!(!marks_in[1].is_empty());
    Ok(())
}

#[laravel::test]
async fn should_render_every_services_section_a_channel_holds_including_any_it_had_before_one_was_the_limit(
    app: Application,
) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let names = ["Promises One", "Promises Two"];

    for name in names {
        let section = create!(Section::factory() {
            r#type: SectionTypeEnum::ServicesContent.value(),
            name: name,
            status: true,
            channel_id: channel.id,
            theme_code: channel.theme.clone(),
        })
        .await?;

        set_options(
            &section,
            &locale(),
            json!({
                "services": [{
                    "service_icon": "icon-cart",
                    "title": format!("{name} Title"),
                    "description": "Description",
                }],
            }),
        )
        .await?;
    }

    let admin = login_as_admin().await?;

    let response = app
        .get(route("shop.appearance.preview"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let html = response.text();

    for name in names {
        assert!(html.contains(&format!("{name} Title")));
    }
    Ok(())
}

// Events

/// The before and after events a write announces.
#[derive(Clone, Copy)]
enum WriteEvents {
    DraftSave,
    Create,
}

/// `it('should announce every write it makes, before and after')`.
async fn announce_every_write_it_makes_before_and_after(
    app: Application,
    route_name: &str,
    events: WriteEvents,
    payload: Value,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let fake = event::fake();

    let admin = login_as_admin().await?;

    app.post(section_route(route_name, &section))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_ok();

    match events {
        // `section.draft.save.before` and `section.draft.save.after`.
        WriteEvents::DraftSave => {
            fake.assert_dispatched::<SectionDraftSaving>();
            fake.assert_dispatched::<SectionDraftSaved>();
        }
        // `section.create.before` and `section.create.after`.
        WriteEvents::Create => {
            fake.assert_dispatched::<SectionCreating>();
            fake.assert_dispatched::<SectionCreated>();
        }
    }
    Ok(())
}

macro_rules! announce_every_write_it_makes_before_and_after {
    ($($name:ident => ($route:expr, $events:expr, $payload:expr)),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                announce_every_write_it_makes_before_and_after(app, $route, $events, $payload).await
            }
        )+
    };
}

announce_every_write_it_makes_before_and_after! {
    should_announce_every_write_it_makes_before_and_after__dataset_draft_saved => (
        "admin.appearance.sections.draft",
        WriteEvents::DraftSave,
        json!({ "options": { "html": "<p>d</p>" } })
    ),
    should_announce_every_write_it_makes_before_and_after__dataset_status_changed => (
        "admin.appearance.sections.status",
        WriteEvents::DraftSave,
        json!({ "status": false })
    ),
    should_announce_every_write_it_makes_before_and_after__dataset_section_duplicated => (
        "admin.appearance.sections.duplicate",
        WriteEvents::Create,
        json!({})
    ),
}

#[laravel::test]
async fn should_announce_a_publish_for_each_section_it_releases_before_and_after(
    app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>ready</p>" }))
        .await
        .assert_ok();

    let events = event::fake();

    publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    // `section.update.before` and `section.update.after`.
    events.assert_dispatched::<SectionUpdating>();

    events.assert_dispatched::<SectionUpdated>();
    Ok(())
}

#[laravel::test]
async fn should_announce_a_discard_for_each_section_it_reverts_before_and_after(
    app: Application,
) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>regret</p>" }))
        .await
        .assert_ok();

    let events = event::fake();

    discard_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    // `section.draft.discard.before` and `section.draft.discard.after`.
    events.assert_dispatched::<SectionDraftDiscarding>();

    events.assert_dispatched::<SectionDraftDiscarded>();
    Ok(())
}

#[laravel::test]
async fn should_announce_a_media_upload_before_and_after(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    upload(&app, &admin, &section, fake_image("slide.jpg"))
        .await
        .assert_ok();

    // `section.media.upload.before` and `section.media.upload.after`.
    events.assert_dispatched::<SectionMediaUploading>();

    events.assert_dispatched::<SectionMediaUploaded>();
    Ok(())
}

#[laravel::test]
async fn should_announce_a_reorder_before_and_after(app: Application) -> laravel::Result<()> {
    let first = a_section().await?;

    let second = a_section().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[second.id, first.id]).await.assert_ok();

    // `section.reorder.before` and `section.reorder.after`.
    events.assert_dispatched::<SectionReordering>();

    events.assert_dispatched::<SectionReordered>();
    Ok(())
}

// Publishing

/// `it('should offer no endpoint that releases a single section')`.
async fn offer_no_endpoint_that_releases_a_single_section(app: Application, action: &str) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    save_draft(&app, &admin, &section, json!({ "html": "<p>staged</p>" }))
        .await
        .assert_ok();

    let response = app
        .post(format!(
            "/{}/appearance/sections/{}/{action}",
            config::admin_url(),
            section.id
        ))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    assert!(response.status().as_u16() >= 400);

    assert_eq!(
        draft_options_of(&section, &locale()).await?,
        Some(json!({ "html": "<p>staged</p>" }))
    );
    Ok(())
}

macro_rules! offer_no_endpoint_that_releases_a_single_section {
    ($($name:ident => $action:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                offer_no_endpoint_that_releases_a_single_section(app, $action).await
            }
        )+
    };
}

offer_no_endpoint_that_releases_a_single_section! {
    should_offer_no_endpoint_that_releases_a_single_section__publish => "publish",
    should_offer_no_endpoint_that_releases_a_single_section__discard => "discard",
}

#[laravel::test]
async fn should_refuse_to_publish_a_theme_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(theme_route("admin.appearance.sections.publish", "no-such-theme", None))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_announce_nothing_when_there_is_no_pending_edit_to_publish(app: Application) -> laravel::Result<()> {
    a_section().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    publish_drafts(&app, &admin, None)
        .await?
        .assert_ok()
        .assert_json_path("published", 0);

    // `section.update.after`.
    events.assert_not_dispatched::<SectionUpdated>();
    Ok(())
}

// Pending Changes

#[laravel::test]
async fn should_hold_a_new_section_back_from_the_storefront_until_it_is_published(
    app: Application,
) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let theme = channel
        .theme
        .clone()
        .filter(|theme| !theme.is_empty())
        .unwrap_or_else(|| "default".to_owned());

    let admin = login_as_admin().await?;

    let response = app
        .post(theme_route(
            "admin.appearance.sections.store",
            &theme,
            Some(&channel.code),
        ))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Fresh Section",
            "type": SectionTypeEnum::StaticContent.value(),
        }))
        .await;

    response.assert_ok();

    let section = Section::find_or_fail(section_id_of(&response)).await?;

    assert!(!section.status);
    assert_eq!(section.draft_status, Some(true));
    assert!(sections::has_draft(&section).await?);

    publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    let section = fresh(&section).await?;

    assert!(section.status);
    assert_eq!(section.draft_status, None);
    Ok(())
}

#[laravel::test]
async fn should_hold_a_status_change_until_it_is_published(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    set_status(&app, &admin, &section, false)
        .await
        .assert_ok()
        .assert_json_path("has_draft", true);

    let held = fresh(&section).await?;

    assert!(held.status);
    assert_eq!(held.draft_status, Some(false));

    publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    assert!(!fresh(&section).await?.status);
    Ok(())
}

#[laravel::test]
async fn should_hold_a_reorder_until_it_is_published(app: Application) -> laravel::Result<()> {
    let first = a_section().await?;

    let second = a_section().await?;

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[second.id, first.id]).await.assert_ok();

    let held = fresh(&second).await?;

    assert_eq!(held.draft_sort_order, Some(1));
    assert_ne!(held.sort_order, 1);

    publish_drafts(&app, &admin, Some(&second)).await?.assert_ok();

    let published = fresh(&second).await?;

    assert_eq!(published.sort_order, 1);
    assert_eq!(published.draft_sort_order, None);
    Ok(())
}

#[laravel::test]
async fn should_stage_only_the_sections_a_reorder_actually_moved(app: Application) -> laravel::Result<()> {
    let first = make_section(SectionAttributes {
        sort_order: Some(5),
        ..SectionAttributes::default()
    })
    .await?;

    let second = make_section(SectionAttributes {
        sort_order: Some(6),
        ..SectionAttributes::default()
    })
    .await?;

    let third = make_section(SectionAttributes {
        sort_order: Some(9),
        ..SectionAttributes::default()
    })
    .await?;

    let admin = login_as_admin().await?;

    reorder(&app, &admin, &[first.id, third.id, second.id])
        .await
        .assert_ok()
        .assert_json_path(&format!("pending.{}", first.id), false)
        .assert_json_path(&format!("pending.{}", third.id), true)
        .assert_json_path(&format!("pending.{}", second.id), true);

    assert_eq!(fresh(&first).await?.draft_sort_order, None);
    Ok(())
}

// Discarding

#[laravel::test]
async fn should_put_a_staged_change_back_where_it_was_when_it_is_discarded(app: Application) -> laravel::Result<()> {
    let section = a_section().await?;

    let admin = login_as_admin().await?;

    set_status(&app, &admin, &section, false).await.assert_ok();

    discard_drafts(&app, &admin, Some(&section))
        .await?
        .assert_ok()
        .assert_json_path("discarded", 1);

    let section = fresh(&section).await?;

    assert_eq!(section.draft_status, None);
    assert!(section.status);
    Ok(())
}

// Media Cleanup

/// `makeSection(['type' => image_carousel])`.
async fn image_carousel() -> laravel::Result<Section> {
    make_section(SectionAttributes {
        r#type: Some(SectionTypeEnum::ImageCarousel.value()),
        ..SectionAttributes::default()
    })
    .await
}

#[laravel::test]
async fn should_delete_the_uploads_a_discarded_draft_brought_with_it(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = image_carousel().await?;

    let admin = login_as_admin().await?;

    let published = path_of(&upload(&app, &admin, &section, fake_image("kept.jpg")).await);

    draft_image(&app, &admin, &section, &published, "kept").await;

    publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    let drafted = path_of(&upload(&app, &admin, &section, fake_image("thrown-away.jpg")).await);

    draft_image(&app, &admin, &section, &drafted, "draft").await;

    discard_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    disk.assert_missing(&drafted).await;

    disk.assert_exists(&published).await;
    Ok(())
}

#[laravel::test]
async fn should_delete_the_upload_a_published_draft_replaced(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = image_carousel().await?;

    let admin = login_as_admin().await?;

    let mut staged = Vec::new();

    for name in ["old.jpg", "new.jpg"] {
        let path = path_of(&upload(&app, &admin, &section, fake_image(name)).await);

        draft_image(&app, &admin, &section, &path, name).await;

        publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

        staged.push(path);
    }

    disk.assert_missing(&staged[0]).await;

    disk.assert_exists(&staged[1]).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_a_fresh_upload_that_a_draft_saved_before_it_reached_the_server_does_not_name(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = image_carousel().await?;

    let admin = login_as_admin().await?;

    let path = path_of(&upload(&app, &admin, &section, fake_image("just-uploaded.jpg")).await);

    draft_image(&app, &admin, &section, "", "slide").await;

    disk.assert_exists(&path).await;

    draft_image(&app, &admin, &section, &path, "slide").await;

    disk.assert_exists(&path).await;
    Ok(())
}

#[laravel::test]
async fn should_delete_an_upload_no_draft_named_once_it_is_no_longer_fresh(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = image_carousel().await?;

    let admin = login_as_admin().await?;

    let path = path_of(&upload(&app, &admin, &section, fake_image("abandoned.jpg")).await);

    app.travel((sections::UNSAVED_UPLOAD_GRACE_MINUTES + 1).minutes());

    draft_image(&app, &admin, &section, "", "slide").await;

    disk.assert_missing(&path).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_an_upload_that_only_custom_html_points_at(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = a_section().await?;

    let admin = login_as_admin().await?;

    let path = path_of(&upload(&app, &admin, &section, fake_image("in-html.jpg")).await);

    save_draft(
        &app,
        &admin,
        &section,
        json!({ "html": format!(r#"<img src="/{path}" alt="in html">"#), "css": "" }),
    )
    .await
    .assert_ok();

    publish_drafts(&app, &admin, Some(&section)).await?.assert_ok();

    disk.assert_exists(&path).await;
    Ok(())
}

/// `it('should clear a section media directory however the section is deleted')`.
async fn clear_a_section_media_directory_however_the_section_is_deleted(how: &str) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let section = image_carousel().await?;

    let directory = format!(
        "themes/{}/sections/{}",
        section.theme_code.as_deref().unwrap_or_default(),
        section.id
    );

    let probe = format!("{directory}/probe.webp");

    storage::put(&probe, "x").await?;

    disk.assert_exists(&probe).await;

    match how {
        "model" => section.delete().await?,
        "repository" => sections::delete(section.id).await?,
        "collection" => {
            for section in Section::query().filter(Section::id.eq(section.id)).get().await? {
                section.delete().await?;
            }
        }
        _ => unreachable!("no such way"),
    }

    // `Storage::exists($directory)`: neither a file nor a directory is left there.
    assert!(!storage::exists(&directory).await? && !storage::directory_exists(&directory).await?);
    Ok(())
}

macro_rules! clear_a_section_media_directory_however_the_section_is_deleted {
    ($($name:ident => $how:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(_app: Application) -> laravel::Result<()> {
                clear_a_section_media_directory_however_the_section_is_deleted($how).await
            }
        )+
    };
}

clear_a_section_media_directory_however_the_section_is_deleted! {
    should_clear_a_section_media_directory_however_the_section_is_deleted__model => "model",
    should_clear_a_section_media_directory_however_the_section_is_deleted__repository => "repository",
    should_clear_a_section_media_directory_however_the_section_is_deleted__collection => "collection",
}
