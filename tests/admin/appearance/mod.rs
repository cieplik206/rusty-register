//! Port of `packages/Webkul/Admin/tests/Feature/Appearance`.

mod fixtures;

mod footer_columns;
mod section;
mod section_draft;
mod section_link_scheme;
mod section_routing;
mod section_schema;
mod section_type;
mod section_type_order;
mod slide_schedule;
mod theme_customize;
mod theme_gallery;

use app::models::core::Channel;
use app::models::theme::{Section, SectionTranslation};
use app::support::core::config;
use app::support::routes::Param;
use app::support::translator;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use serde_json::Value;

use crate::support::{merge, route_with};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `core()->getDefaultChannel()`.
async fn default_channel() -> laravel::Result<Channel> {
    crate::support::product::default_channel().await
}

/// `$channel->theme`, as the editor's routes take it.
fn theme_of(channel: &Channel) -> String {
    channel.theme.clone().unwrap_or_default()
}

/// `route($name, ['code' => $code, 'channel' => $channel])`: an editor route of a theme, scoped to
/// a channel when one is named.
fn theme_route(name: &str, code: &str, channel: Option<&str>) -> String {
    let mut params = vec![Param::Named("code".to_owned(), code.to_owned())];

    if let Some(channel) = channel {
        params.push(Param::Named("channel".to_owned(), channel.to_owned()));
    }

    route_with(name, params)
}

/// `route($name, $section->id)`.
fn section_route(name: &str, section: &Section) -> String {
    route_with(name, vec![section.id.into()])
}

/// `app()->getLocale()`.
fn locale() -> String {
    translator::locale()
}

/// `$section->fresh()`.
async fn fresh(section: &Section) -> laravel::Result<Section> {
    Section::find_or_fail(section.id).await
}

/// `$section->fresh()->translate($locale)`: the section's translation in a locale, if it has one.
async fn translation(section: &Section, locale: &str) -> laravel::Result<Option<SectionTranslation>> {
    SectionTranslation::query()
        .filter(SectionTranslation::section_id.eq(section.id))
        .filter(SectionTranslation::locale.eq(locale))
        .first()
        .await
}

/// `$section->fresh()->translate($locale)->options`.
async fn options_of(section: &Section, locale: &str) -> laravel::Result<Option<Value>> {
    Ok(translation(section, locale)
        .await?
        .and_then(|translation| translation.options))
}

/// `$section->fresh()->translate($locale)->draft_options`.
async fn draft_options_of(section: &Section, locale: &str) -> laravel::Result<Option<Value>> {
    Ok(translation(section, locale)
        .await?
        .and_then(|translation| translation.draft_options))
}

/// `$section->translateOrNew($locale)->options = $options; $section->save()`.
async fn set_options(section: &Section, locale: &str, options: Value) -> laravel::Result<()> {
    SectionTranslation::update_or_create(
        SectionTranslation::section_id.eq(section.id) & SectionTranslation::locale.eq(locale),
        create!(SectionTranslation {
            options: Some(options),
            ..
        }),
    )
    .await?;
    Ok(())
}

/// `$section->translateOrNew($locale)->draft_options = $options; $section->save()`.
async fn set_draft_options(section: &Section, locale: &str, options: Value) -> laravel::Result<()> {
    SectionTranslation::update_or_create(
        SectionTranslation::section_id.eq(section.id) & SectionTranslation::locale.eq(locale),
        create!(SectionTranslation {
            draft_options: Some(options),
            ..
        }),
    )
    .await?;
    Ok(())
}

/// `Section::query()->where('type', $type)->get()->each->delete()`.
async fn delete_sections_of_type(r#type: &str) -> laravel::Result<()> {
    for section in Section::query().filter(Section::r#type.eq(r#type)).get().await? {
        section.delete().await?;
    }
    Ok(())
}

/// `config('themes.shop.default')`.
fn default_theme_config() -> Value {
    config::get("themes.shop.default").cloned().unwrap_or(Value::Null)
}

/// `config(['themes.shop.<code>' => array_merge(config('themes.shop.default'), $overrides)])`:
/// registers a storefront theme built from the default one.
fn register_shop_theme(code: &str, overrides: Value) {
    config::set(&format!("themes.shop.{code}"), merge(default_theme_config(), overrides));
}

/// Every occurrence of `data-section-id="<id>"` in a page, in order.
fn section_marks(html: &str) -> Vec<String> {
    let marker = "data-section-id=\"";

    html.match_indices(marker)
        .filter_map(|(at, _)| {
            let rest = &html[at + marker.len()..];
            let end = rest.find('"')?;
            let id = &rest[..end];

            (!id.is_empty() && id.chars().all(|c| c.is_ascii_digit())).then(|| id.to_owned())
        })
        .collect()
}

/// The sections editor works on the theme `theme` of the channel `channel`: the page hands it
/// both, and it posts new sections to `admin.appearance.sections.store` for them.
fn assert_editor_scoped(response: &laravel::testing::TestResponse, theme: &str, channel: &str) {
    let props = crate::support::page_props(response);
    assert_eq!(props["scopedTheme"], serde_json::json!(theme), "the editor's theme");
    assert_eq!(
        props["scopedChannel"]["code"],
        serde_json::json!(channel),
        "the editor's channel"
    );
    crate::support::assert_screen_source_contains(
        "Admin/Appearance/Sections/Index",
        ":store-url=\"$route('admin.appearance.sections.store', { 'code': $page.props.scopedTheme, 'channel': $page.props.scopedChannel?.code })\"",
    );
}
