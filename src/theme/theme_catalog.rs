//! Port of `Webkul\Theme\ThemeCatalog`: the themes the gallery shows, those this installation
//! registers (`config('themes.shop')`) and those the marketplace offers
//! (`Theme/src/Resources/catalog.php`, dumped to `resources/data/theme/catalog.json`).

use std::sync::LazyLock;

use serde_json::{Map, Value, json};

use crate::models::core::{Channel, ChannelTranslation};
use crate::models::theme::Section;
use crate::support::core::config;
use crate::support::theme;
use crate::support::translator;

/// `ThemeCatalog::STATUS_ACTIVE`: a channel runs the theme.
pub const STATUS_ACTIVE: &str = "active";

/// `ThemeCatalog::STATUS_INSTALLED`: the theme is registered but no channel runs it.
pub const STATUS_INSTALLED: &str = "installed";

/// `ThemeCatalog::STATUS_AVAILABLE`: the marketplace offers the theme; it is not installed.
pub const STATUS_AVAILABLE: &str = "available";

/// `require 'Theme/src/Resources/catalog.php'`: the marketplace themes, each with its `code`,
/// name, description, screenshot, demo and store page.
pub fn entries() -> Vec<Value> {
    static ENTRIES: LazyLock<Vec<Value>> = LazyLock::new(|| {
        serde_json::from_str(include_str!("../../resources/data/theme/catalog.json"))
            .expect("the theme catalog is valid JSON")
    });

    ENTRIES.clone()
}

/// A channel with the name it shows in the current locale.
struct NamedChannel {
    channel: Channel,
    name: String,
}

/// `$this->channelRepository->all()`, each channel with its translated name.
async fn channels() -> laravel::Result<Vec<NamedChannel>> {
    let channels = Channel::query().order_by(Channel::id).get().await?;
    let translations = ChannelTranslation::query().get().await?;

    let locale = translator::locale();
    let fallback = translator::fallback_locale();

    Ok(channels
        .into_iter()
        .map(|channel| {
            let name_in = |locale: &str| {
                translations
                    .iter()
                    .find(|translation| translation.channel_id == channel.id && translation.locale == locale)
                    .map(|translation| translation.name.clone())
            };
            let name = name_in(&locale).or_else(|| name_in(&fallback)).unwrap_or_default();

            NamedChannel { channel, name }
        })
        .collect())
}

/// `config('themes.shop', [])`, in the order it registers them.
fn installed() -> Map<String, Value> {
    config::get("themes.shop")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

/// Port of `ThemeCatalog::all`: every installed and marketplace theme, with its `status`,
/// `is_installed`, the channels it is `active_on`, `screenshot`, `url` and `demo_url`; active
/// themes first, available ones last.
pub async fn all() -> laravel::Result<Vec<Value>> {
    let installed = installed();
    let channels = channels().await?;
    let entries = entries();

    let entry_of = |code: &str| {
        entries
            .iter()
            .rev()
            .find(|entry| entry.get("code").and_then(Value::as_str) == Some(code))
    };

    let mut codes: Vec<String> = installed.keys().cloned().collect();
    for entry in &entries {
        let code = match entry.get("code") {
            Some(Value::String(code)) => code.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        };

        if !codes.contains(&code) {
            codes.push(code);
        }
    }

    let mut themes: Vec<Value> = Vec::with_capacity(codes.len());

    for code in codes {
        themes.push(build(&code, installed.get(&code), entry_of(&code), &channels)?);
    }

    themes.sort_by(|a, b| {
        let key = |theme: &Value| {
            (
                weight(theme["status"].as_str().unwrap_or_default()),
                theme["name"].as_str().unwrap_or_default().to_owned(),
            )
        };

        key(a).cmp(&key(b))
    });

    Ok(themes)
}

/// Port of `ThemeCatalog::find`.
pub async fn find(code: &str) -> laravel::Result<Option<Value>> {
    Ok(all()
        .await?
        .into_iter()
        .find(|theme| theme["code"].as_str() == Some(code)))
}

/// Port of `ThemeCatalog::isInstalled`: whether `config('themes.shop')` registers the theme.
pub fn is_installed(code: &str) -> bool {
    installed()
        .get(code)
        .is_some_and(|theme| theme.is_object() || theme.is_array())
}

/// Port of `ThemeCatalog::activeChannels`: the channels running an installed theme.
pub async fn active_channels(code: &str) -> laravel::Result<Vec<Channel>> {
    if !is_installed(code) {
        return Ok(Vec::new());
    }

    Ok(Channel::query()
        .order_by(Channel::id)
        .get()
        .await?
        .into_iter()
        .filter(|channel| channel.theme.as_deref() == Some(code))
        .collect())
}

/// Port of `ThemeCatalog::isActive`: whether a channel (that channel, when one is given) runs the
/// theme.
pub async fn is_active(code: &str, channel_id: Option<u32>) -> laravel::Result<bool> {
    let channels = active_channels(code).await?;

    Ok(match channel_id {
        None => !channels.is_empty(),
        Some(channel_id) => channels.iter().any(|channel| channel.id == channel_id),
    })
}

/// Port of `ThemeCatalog::sectionCount`: the sections a channel holds for a theme.
pub async fn section_count(channel_id: u32, theme_code: &str) -> laravel::Result<u64> {
    Section::query()
        .filter(Section::channel_id.eq(channel_id))
        .filter(Section::theme_code.eq(theme_code))
        .count()
        .await
}

/// `ThemeCatalog::build($code, $config, $entry, $channels)`.
fn build(
    code: &str,
    config: Option<&Value>,
    entry: Option<&Value>,
    channels: &[NamedChannel],
) -> laravel::Result<Value> {
    let is_installed = config.is_some_and(|config| !config.is_null());

    let from_entry = |key: &str| {
        entry
            .and_then(|entry| entry.get(key))
            .filter(|value| !value.is_null())
            .cloned()
    };

    let name = from_entry("name")
        .or_else(|| {
            config
                .and_then(|config| config.get("name"))
                .filter(|name| !name.is_null())
                .cloned()
        })
        .unwrap_or_else(|| json!(code));

    let active_on: Vec<Value> = channels
        .iter()
        .filter(|channel| channel.channel.theme.as_deref() == Some(code))
        .map(|channel| json!({ "id": channel.channel.id, "name": channel.name }))
        .collect();

    let status = if !is_installed {
        STATUS_AVAILABLE
    } else if !active_on.is_empty() {
        STATUS_ACTIVE
    } else {
        STATUS_INSTALLED
    };

    let screenshot = screenshot_url(from_entry("screenshot").as_ref().and_then(Value::as_str))?;

    Ok(json!({
        "code": code,
        "name": name,
        "author": from_entry("author"),
        "version": from_entry("version"),
        "url": from_entry("url"),
        "demo_url": from_entry("demo_url"),
        "screenshot": screenshot,
        "rating": from_entry("rating"),
        "tags": from_entry("tags").unwrap_or_else(|| json!([])),
        "description": from_entry("description"),
        "is_installed": is_installed,
        "active_on": active_on,
        "status": status,
    }))
}

/// `ThemeCatalog::screenshotUrl($screenshot)`: a remote screenshot as it is, a bundled one from
/// the admin build.
fn screenshot_url(screenshot: Option<&str>) -> laravel::Result<Option<String>> {
    let Some(screenshot) = screenshot.filter(|screenshot| !screenshot.trim().is_empty()) else {
        return Ok(None);
    };

    if screenshot.starts_with("http://") || screenshot.starts_with("https://") {
        return Ok(Some(screenshot.to_owned()));
    }

    theme::asset(screenshot, Some("admin")).map(Some)
}

/// `ThemeCatalog::weight($status)`: the order the statuses are listed in.
fn weight(status: &str) -> u8 {
    match status {
        STATUS_ACTIVE => 0,
        STATUS_INSTALLED => 1,
        _ => 2,
    }
}
