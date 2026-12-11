//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/FooterColumnsTest.php`.

use app::models::core::Channel;
use app::models::theme::Section;
use app::support::core::config;
use app::theme::section_types::SectionType;
use app::theme::{SectionTypeEnum, section_schema};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::fixtures::{self, NARROW_FOOTER_LINKS};
use super::{
    default_channel, draft_options_of, locale, options_of, register_shop_theme, section_route, set_options, theme_route,
};
use crate::support::{admin_session, login_as_admin, route};

/// The `beforeEach`: `config(['responsecache.enabled' => false])`.
fn disable_response_cache() {
    config::set("responsecache.enabled", json!(false));
}

/// `footerWith($options, $channel)`: the channel's only footer, holding the given stored options.
async fn footer_with(options: Value, channel: Option<Channel>) -> laravel::Result<Section> {
    let channel = match channel {
        Some(channel) => channel,
        None => default_channel().await?,
    };

    for section in Section::query()
        .filter(Section::r#type.eq(SectionTypeEnum::FooterLinks.value()))
        .filter(Section::channel_id.eq(channel.id))
        .get()
        .await?
    {
        section.delete().await?;
    }

    let section = create!(Section::factory() {
        r#type: SectionTypeEnum::FooterLinks.value(),
        status: true,
        channel_id: channel.id,
        theme_code: channel.theme.clone(),
    })
    .await?;

    set_options(&section, &locale(), options).await?;

    Section::find_or_fail(section.id).await
}

/// `footerColumn(...$titles)`: a column of footer links, one per title.
fn footer_column(titles: &[&str]) -> Value {
    Value::Array(
        titles
            .iter()
            .map(|title| json!({ "title": title, "url": format!("/{}", title.to_lowercase()) }))
            .collect(),
    )
}

/// The `narrow` theme, whose footer lays out three columns at most.
fn register_narrow_theme() {
    fixtures::register();

    register_shop_theme("narrow", json!({ "customize": { "sections": [NARROW_FOOTER_LINKS] } }));
}

/// `array_keys($options)`.
fn keys(options: &Value) -> Vec<String> {
    options
        .as_object()
        .map(|options| options.keys().cloned().collect())
        .unwrap_or_default()
}

/// `$section->fresh()->translate(app()->getLocale())->draft_options`.
async fn draft(section: &Section) -> laravel::Result<Value> {
    Ok(draft_options_of(section, &locale()).await?.unwrap_or(Value::Null))
}

// Schema

#[laravel::test]
async fn should_let_the_operator_add_columns_rather_than_fixing_how_many_there_are(
    _app: Application,
) -> laravel::Result<()> {
    disable_response_cache();

    let schema = section_schema::for_(SectionTypeEnum::FooterLinks.value(), None).await?;

    assert_eq!(schema.len(), 1);
    assert_eq!(schema[0]["key"], json!("columns"));
    assert_eq!(schema[0]["type"], json!(section_schema::REPEATER));
    assert!(schema[0].get("max").is_none());

    let fields: Vec<Value> = schema[0]["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|field| field["key"].clone())
        .collect();

    assert_eq!(fields, vec![json!("links")]);
    Ok(())
}

// Empty Columns

#[laravel::test]
async fn should_leave_out_a_column_the_operator_added_and_left_empty(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(json!([]), None).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": {
                "columns": [
                    { "links": footer_column(&["First"]) },
                    { "links": [] },
                    [],
                    { "links": [{ "title": "", "url": "" }] },
                    {
                        "links": [
                            { "title": "Second", "url": "" },
                            { "title": "", "url": "" },
                            { "title": "", "url": "/typed-first" },
                        ],
                    },
                ],
            },
        }))
        .await
        .assert_ok();

    assert_eq!(
        draft(&section).await?,
        json!({
            "column_1": footer_column(&["First"]),
            "column_2": [{ "title": "Second", "url": "" }, { "title": "", "url": "/typed-first" }],
        })
    );
    Ok(())
}

#[laravel::test]
async fn should_not_let_an_empty_column_take_one_of_the_columns_a_theme_footer_lays_out(
    app: Application,
) -> laravel::Result<()> {
    disable_response_cache();

    register_narrow_theme();

    let channel = create!(Channel::factory() { theme: Some("narrow".to_owned()) }).await?;

    let section = footer_with(json!([]), Some(channel)).await?;

    let admin = login_as_admin().await?;

    let mut columns = vec![json!({ "links": [] })];
    columns.extend((1..=3).map(|number| json!({ "links": footer_column(&[&format!("Link {number}")]) })));

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({ "options": { "columns": columns } }))
        .await
        .assert_ok();

    let draft = draft(&section).await?;

    assert_eq!(keys(&draft), vec!["column_1", "column_2", "column_3"]);
    assert_eq!(draft["column_3"][0]["title"], json!("Link 3"));
    Ok(())
}

#[laravel::test]
async fn should_not_draw_an_empty_column_a_footer_was_already_saved_with(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    footer_with(
        json!({
            "column_1": footer_column(&["Only Column Link"]),
            "column_2": [],
            "column_3": [{ "title": "", "url": "" }],
        }),
        None,
    )
    .await?;

    let response = app.get(route("shop.home.index")).await;

    response.assert_ok().assert_see("Only Column Link");

    let content = response.text();

    // `Str::between($content, '<footer', '</footer>')`: after the first opening, before the last
    // closing.
    let footer = content
        .find("<footer")
        .map(|start| &content[start + "<footer".len()..])
        .map(|rest| rest.rfind("</footer>").map_or(rest, |end| &rest[..end]))
        .unwrap_or(&content);

    assert_eq!(footer.matches("<ul").count(), 2);
    Ok(())
}

// Editor

#[laravel::test]
async fn should_hand_the_editor_a_saved_two_column_footer_as_a_list_of_columns(
    app: Application,
) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(
        json!({
            "column_1": footer_column(&["About", "Careers"]),
            "column_2": footer_column(&["Help"]),
        }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(section_route("admin.appearance.sections.fields", &section))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("options.columns", 2)
        .assert_json_path("options.columns.0.links.1.title", "Careers")
        .assert_json_path("options.columns.1.links.0.title", "Help");
    Ok(())
}

#[laravel::test]
async fn should_read_stored_columns_in_their_numbered_order_past_nine(_app: Application) -> laravel::Result<()> {
    disable_response_cache();

    let mut options = serde_json::Map::new();

    for number in [10, 2, 1] {
        options.insert(
            format!("column_{number}"),
            footer_column(&[&format!("Column {number}")]),
        );
    }

    let columns =
        SectionType::core(SectionTypeEnum::FooterLinks).prepare_for_editor(Value::Object(options))["columns"].clone();

    let titles: Vec<Value> = columns
        .as_array()
        .into_iter()
        .flatten()
        .map(|column| column["links"][0]["title"].clone())
        .collect();

    assert_eq!(titles, vec![json!("Column 1"), json!("Column 2"), json!("Column 10")]);
    Ok(())
}

// Storefront Columns

#[laravel::test]
async fn should_store_edited_columns_as_the_numbered_keys_the_storefront_reads(
    app: Application,
) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(json!([]), None).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": {
                "columns": [
                    { "links": footer_column(&["One"]) },
                    { "links": footer_column(&["Two"]) },
                    { "links": footer_column(&["Three"]) },
                    { "links": footer_column(&["Four"]) },
                ],
            },
        }))
        .await
        .assert_ok();

    let draft = draft(&section).await?;

    assert_eq!(keys(&draft), vec!["column_1", "column_2", "column_3", "column_4"]);
    assert_eq!(draft["column_4"][0]["title"], json!("Four"));
    Ok(())
}

#[laravel::test]
async fn should_render_every_configured_footer_column_on_the_storefront(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    footer_with(
        json!({
            "column_1": footer_column(&["First Column Link"]),
            "column_2": footer_column(&["Second Column Link"]),
            "column_3": footer_column(&["Third Column Link"]),
            "column_4": footer_column(&["Fourth Column Link"]),
        }),
        None,
    )
    .await?;

    app.get(route("shop.home.index"))
        .await
        .assert_ok()
        .assert_see_in_order(&[
            "First Column Link",
            "Second Column Link",
            "Third Column Link",
            "Fourth Column Link",
        ]);
    Ok(())
}

#[laravel::test]
async fn should_publish_an_edited_column_count_as_the_columns_the_storefront_renders(
    app: Application,
) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(json!({ "column_1": footer_column(&["Old Link"]) }), None).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({
            "options": {
                "columns": [
                    { "links": footer_column(&["Kept Link"]) },
                    { "links": footer_column(&["Added Link"]) },
                    { "links": footer_column(&["Third Added Link"]) },
                ],
            },
        }))
        .await
        .assert_ok();

    app.post(theme_route(
        "admin.appearance.sections.publish",
        section.theme_code.as_deref().unwrap_or_default(),
        None,
    ))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_ok();

    let published = options_of(&section, &locale()).await?.unwrap_or(Value::Null);

    assert_eq!(keys(&published), vec!["column_1", "column_2", "column_3"]);
    assert_eq!(published["column_3"][0]["title"], json!("Third Added Link"));
    Ok(())
}

// Theme Limits

#[laravel::test]
async fn should_hold_a_theme_footer_to_the_number_of_columns_it_lays_out(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    register_narrow_theme();

    let channel = create!(Channel::factory() { theme: Some("narrow".to_owned()) }).await?;

    let section = footer_with(json!([]), Some(channel)).await?;

    assert_eq!(
        section_schema::for_(SectionTypeEnum::FooterLinks.value(), Some("narrow")).await?[0]["max"],
        json!(3)
    );

    let admin = login_as_admin().await?;

    let columns: Vec<Value> = (1..=5)
        .map(|number| json!({ "links": footer_column(&[&format!("Link {number}")]) }))
        .collect();

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({ "options": { "columns": columns } }))
        .await
        .assert_ok();

    assert_eq!(keys(&draft(&section).await?), vec!["column_1", "column_2", "column_3"]);
    Ok(())
}

// Stored Shape

#[laravel::test]
async fn should_keep_a_footer_posted_in_the_stored_shape_as_it_was_sent(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(json!([]), None).await?;

    let admin = login_as_admin().await?;

    app.post(section_route("admin.appearance.sections.draft", &section))
        .with_session(admin_session(&admin))
        .json(json!({ "options": { "column_1": footer_column(&["Legacy Link"]) } }))
        .await
        .assert_ok();

    assert_eq!(
        draft(&section).await?,
        json!({ "column_1": footer_column(&["Legacy Link"]) })
    );
    Ok(())
}

// Editor

#[laravel::test]
async fn should_hand_the_editor_an_empty_footer_as_no_columns_yet(app: Application) -> laravel::Result<()> {
    disable_response_cache();

    let section = footer_with(json!([]), None).await?;

    let admin = login_as_admin().await?;

    app.get(section_route("admin.appearance.sections.fields", &section))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("options.columns", json!([]));
    Ok(())
}
