//! Port of `Webkul\Admin\Http\Controllers\Appearance\ThemeController`: the theme gallery, the
//! report of what switching a channel's theme leaves behind, and activating a theme.

use laravel::model::update;
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{Halt, input, json_message, settle};
use crate::events::{ChannelUpdated, ChannelUpdating};
use crate::http::validation::validate;
use crate::models::core::Channel;
use crate::support::{core, routes, translator};
use crate::theme::theme_catalog;

/// `admin.appearance.themes.index`: every theme of the catalog, and the channels to activate one
/// on.
pub async fn index() -> laravel::Result<Response> {
    let themes = theme_catalog::all().await?;

    let core = core::load().await?;

    let channels: Vec<Value> = core
        .all_channels()
        .iter()
        .map(|channel| json!({ "id": channel.id, "name": core.channel_name(channel) }))
        .collect();

    Ok(crate::admin_ui::page(
        "admin.appearance.themes.index",
        json!({ "themes": themes, "channels": channels }),
    )
    .into_response())
}

/// `admin.appearance.themes.impact`: for each chosen channel running another theme, how many
/// sections it holds for that theme, which switching leaves behind.
pub async fn impact(Params(code): Params<String>) -> laravel::Result<Response> {
    let input = input();

    validate_channels(&input).await?;

    let themes = theme_catalog::all().await?;

    let core = core::load().await?;

    let mut impact = Vec::new();

    for channel in chosen_channels(&input).await? {
        let current_theme = channel.theme.as_deref().filter(|theme| !theme.is_empty());

        let customizations = match current_theme {
            Some(theme) if theme != code => theme_catalog::section_count(channel.id, theme).await?,
            _ => 0,
        };

        if customizations == 0 {
            continue;
        }

        let current_theme = current_theme.map(|theme| {
            themes
                .iter()
                .rev()
                .find(|catalog| catalog["code"].as_str() == Some(theme))
                .map(|catalog| catalog["name"].clone())
                .filter(|name| !name.is_null())
                .unwrap_or_else(|| json!(theme))
        });

        impact.push(json!({
            "channel_id": channel.id,
            "channel": channel_name(&core, &channel),
            "current_theme": current_theme,
            "customizations": customizations,
        }));
    }

    Ok(Json(json!({ "impact": impact })).into_response())
}

/// `admin.appearance.themes.activate`: the theme set on each chosen channel.
pub async fn activate(session: Session, Params(code): Params<String>) -> laravel::Result<Response> {
    settle(activate_theme(session, code).await)
}

async fn activate_theme(session: Session, code: String) -> Result<Response, Halt> {
    let input = input();

    validate_channels(&input).await?;

    if !theme_catalog::is_installed(&code) {
        return Err(Halt::Respond(json_message(
            404,
            "admin::app.appearance.themes.index.not-installed",
        )));
    }

    let theme = theme_catalog::find(&code).await?.unwrap_or(Value::Null);

    let channels = chosen_channels(&input).await?;

    for channel in &channels {
        activate_on(channel.clone(), &code).await?;
    }

    let core = core::refresh().await?;

    let names: Vec<String> = channels.iter().map(|channel| channel_name(&core, channel)).collect();

    let theme_name = match &theme["name"] {
        Value::String(name) => name.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };

    session.flash(
        "success",
        translator::trans(
            "admin::app.appearance.themes.index.activate-success",
            &[("theme", &theme_name), ("channel", &names.join(", "))],
        ),
    );

    Ok(Json(json!({ "redirect_url": routes::url("admin.appearance.themes.index", vec![])? })).into_response())
}

/// `ThemeController::activateOn`: the channel's theme saved between `core.channel.update.before`
/// and `core.channel.update.after`.
async fn activate_on(mut channel: Channel, code: &str) -> laravel::Result<()> {
    ChannelUpdating { id: channel.id }.dispatch().await?;

    update!(channel {
        theme: Some(code.to_owned())
    })
    .await?;

    ChannelUpdated { channel }.dispatch().await?;

    Ok(())
}

/// `ThemeController::channelRules`: one or more channels, each an existing one.
async fn validate_channels(input: &Value) -> laravel::Result<()> {
    let ids: Vec<String> = Channel::query()
        .order_by(Channel::id)
        .get()
        .await?
        .iter()
        .map(|channel| channel.id.to_string())
        .collect();

    let each = format!("required|in:{}", ids.join(","));

    validate(
        input,
        &[("channel_ids", "required|array|min:1"), ("channel_ids.*", &each)],
    )
    .await
}

/// `$this->channelRepository->findWhereIn('id', request()->input('channel_ids'))`.
async fn chosen_channels(input: &Value) -> laravel::Result<Vec<Channel>> {
    let ids: Vec<u32> = match &input["channel_ids"] {
        Value::Array(ids) => ids.iter().collect::<Vec<_>>(),
        Value::Object(ids) => ids.values().collect::<Vec<_>>(),
        _ => Vec::new(),
    }
    .into_iter()
    .filter_map(|id| match id {
        Value::Number(number) => number.as_u64().map(|id| id as u32),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    })
    .collect();

    Channel::query()
        .filter(Channel::id.is_in(ids))
        .order_by(Channel::id)
        .get()
        .await
}

/// `$channel->name`, translated in the current locale.
fn channel_name(core: &core::Core, channel: &Channel) -> String {
    core.channel_by_id(channel.id)
        .map(|stored| core.channel_name(stored))
        .unwrap_or_else(|| channel.code.clone())
}
