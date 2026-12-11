//! The query parameters of the Appearance editor's storefront preview, read by Shop's
//! `PreviewChannel` and `PreviewImageTheme` middleware.

use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::support::{acl, core, translator};

/// `PreviewChannel::PARAMETER`: the code of the channel the preview shows.
pub const CHANNEL_PARAMETER: &str = "preview_channel";

/// `PreviewChannel::LOCALE_PARAMETER`: the locale the preview shows the channel in.
pub const LOCALE_PARAMETER: &str = "preview_locale";

/// `PreviewImageTheme::PARAMETER`: the theme whose image sizes the preview's image URLs name.
pub const IMAGE_THEME_PARAMETER: &str = "preview_theme";

/// The permission an admin needs for the preview parameters to take effect.
const PERMISSION: &str = "appearance.sections";

/// The request's query without the preview's parameters, which both middleware drop
/// (`$request->query->remove(...)`) so they never reach the catalog filters.
pub fn without_preview_parameters(mut query: Map<String, Value>) -> Map<String, Value> {
    for parameter in [IMAGE_THEME_PARAMETER, CHANNEL_PARAMETER, LOCALE_PARAMETER] {
        query.remove(parameter);
    }

    query
}

/// Ports of `Webkul\Shop\Http\Middleware\PreviewImageTheme` and `PreviewChannel` (the `preview`
/// group): for an admin who may edit sections, pins the request's images to the previewed theme
/// and switches to the previewed channel, keeping the locale and the currency to ones it offers.
#[middleware]
pub async fn preview(request: Request, next: Next) -> laravel::Result<Response> {
    let core = core::current();
    let query = &core.request().query;

    if let Some(Value::String(theme_code)) = query.get(IMAGE_THEME_PARAMETER)
        && acl::has_permission(PERMISSION)
    {
        crate::image_cache::pin_theme(Some(theme_code));
    }

    if let Some(Value::String(channel_code)) = query.get(CHANNEL_PARAMETER)
        && acl::has_permission(PERMISSION)
        && let Some(channel) = core.channel_by_code(channel_code)
    {
        core.set_current_channel(channel.id);

        let locales: Vec<String> = core
            .channel_locales(channel)
            .iter()
            .map(|locale| locale.code.clone())
            .collect();

        match query.get(LOCALE_PARAMETER) {
            Some(Value::String(locale)) if locales.contains(locale) => translator::set_locale(locale.clone()),
            _ if !locales.contains(&translator::locale()) => {
                if let Some(locale) = core.channel_default_locale(channel) {
                    translator::set_locale(locale.code.clone());
                }
            }
            _ => {}
        }

        let currencies: Vec<String> = core
            .channel_currencies(channel)
            .iter()
            .map(|currency| currency.code.clone())
            .collect();

        if !currencies.contains(&core.current_currency_code())
            && let Some(currency) = core.channel_base_currency(channel)
        {
            core.set_current_currency(&currency.code);
        }

        crate::theme::sections::load_layout_sections().await?;
    }

    Ok(next.run(request).await)
}
