//! Port of `packages/Webkul/FPC/src/Concerns/ForgetsPages.php`: forgetting storefront paths in
//! every cache scope of every channel, on each channel's own host.

use crate::models::core::{Channel, Currency, Locale};
use crate::support::core;

/// Port of `Webkul\FPC\Concerns\ForgetsPages::forgetPages`: drops the cached copies of the paths,
/// skipping empty and repeated entries, in every channel scope and on every channel host.
pub async fn forget_pages(paths: &[Option<&str>]) -> laravel::Result<()> {
    let mut unique: Vec<&str> = Vec::new();
    for path in paths.iter().flatten() {
        if !path.is_empty() && !unique.contains(path) {
            unique.push(path);
        }
    }

    if unique.is_empty() {
        return Ok(());
    }

    let core = core::load().await?;

    for channel in core.all_channels() {
        let urls = channel_urls(channel, &unique);

        for suffix in channel_scopes(channel).await? {
            super::forget_urls(&urls, &suffix).await?;
        }
    }

    Ok(())
}

/// [`forget_pages`] for owned paths, as the listeners collect them.
pub(crate) async fn forget_paths(paths: &[String]) -> laravel::Result<()> {
    let paths: Vec<Option<&str>> = paths.iter().map(|path| Some(path.as_str())).collect();

    forget_pages(&paths).await
}

/// Port of `Webkul\FPC\Concerns\ForgetsPages::homePath`: the path every listing change drops.
pub fn home_path() -> String {
    "/".to_owned()
}

/// Port of `Webkul\FPC\Concerns\ForgetsPages::channelScopes`: the cache name suffix of every
/// locale and currency combination of the channel.
pub async fn channel_scopes(channel: &Channel) -> laravel::Result<Vec<String>> {
    let locales: Vec<Locale> = channel.locales().get().await?;
    let currencies: Vec<Currency> = channel.currencies().get().await?;

    let mut scopes: Vec<String> = Vec::new();

    for locale in &locales {
        for currency in &currencies {
            let scope = format!("{}-{}-{}-", channel.code, locale.code, currency.code);

            if !scopes.contains(&scope) {
                scopes.push(scope);
            }
        }
    }

    Ok(scopes)
}

/// Port of `ForgetsPages::channelUrls`: the addresses the paths are cached under for the channel,
/// on the host the forget runs on and on the channel's own host, since the host is part of every
/// cache key.
fn channel_urls(channel: &Channel, paths: &[&str]) -> Vec<String> {
    let channel_host = channel_host(channel);
    let mut urls: Vec<String> = Vec::new();

    let mut push = |url: String| {
        if !urls.contains(&url) {
            urls.push(url);
        }
    };

    for path in paths {
        let url = core::site_url(path);

        if let Some(channel_host) = &channel_host {
            let host = parse_host(&url).unwrap_or_default();
            let on_channel_host = url.replacen(&format!("//{host}"), &format!("//{channel_host}"), 1);

            push(url);
            push(on_channel_host);
        } else {
            push(url);
        }
    }

    urls
}

/// Port of `ForgetsPages::channelHost`: the host a channel is served on, read from its hostname
/// with or without a scheme.
fn channel_host(channel: &Channel) -> Option<String> {
    let hostname = channel
        .hostname
        .as_deref()
        .map(str::trim)
        .filter(|hostname| !hostname.is_empty())?;

    let hostname = if hostname.contains("://") {
        hostname.to_owned()
    } else {
        format!("http://{hostname}")
    };

    parse_host(&hostname).filter(|host| !host.is_empty())
}

/// `parse_url($url, PHP_URL_HOST)`: the host of the URL, without its port.
fn parse_host(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);

    if let Some(ipv6) = authority.strip_prefix('[') {
        return ipv6.split_once(']').map(|(host, _)| format!("[{host}]"));
    }

    Some(authority.split(':').next().unwrap_or_default().to_owned())
}
