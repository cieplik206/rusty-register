//! `Webkul\Shop\Http\Controllers\SitemapController`: the sitemap index of the current channel and
//! the robots file pointing at it.

use laravel::db::col;
use laravel::prelude::*;
use laravel::storage;

use crate::models::core::Channel;
use crate::models::sitemap::Sitemap;
use crate::support::core;
use crate::support::php;

/// `channelBaseUrl($channel)`: the channel's hostname, else the app url, always with a scheme.
fn channel_base_url(channel: Option<&Channel>) -> String {
    let hostname = channel
        .and_then(|channel| channel.hostname.clone())
        .filter(|hostname| !hostname.is_empty())
        .unwrap_or_else(|| laravel::config().app.url.clone());

    let base_url = hostname.trim_end_matches('/').to_owned();

    let has_scheme = base_url.len() >= 7
        && (base_url[..7].eq_ignore_ascii_case("http://")
            || base_url
                .get(..8)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://")));

    if has_scheme {
        base_url
    } else {
        format!("https://{}", base_url.trim_start_matches('/'))
    }
}

/// `Spatie\Sitemap\SitemapIndex::render()`: each sitemap with its location and, as
/// `Spatie\Sitemap\Tags\Sitemap` sets it, the time it was added as its last modification.
fn render_sitemap_index(urls: &[String]) -> String {
    let last_modified = php::date("Y-m-d\\TH:i:sP", &php::now());

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );

    for url in urls {
        xml.push_str(&format!(
            "    <sitemap>\n        <loc>{}</loc>\n        <lastmod>{last_modified}</lastmod>\n    </sitemap>\n",
            php::e(url)
        ));
    }

    xml.push_str("</sitemapindex>\n");

    xml
}

/// `shop.sitemap.index`.
pub async fn index() -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel = core.current_channel();
    let base_url = channel_base_url(channel);

    let disk = storage::disk("public")?;

    let sitemaps = match channel {
        Some(channel) => {
            Sitemap::query()
                .join(
                    "sitemap_channels",
                    col("sitemap_channels.sitemap_id").eq(col("sitemaps.id")),
                )
                .filter(col("sitemap_channels.channel_id").eq(channel.id))
                .get()
                .await?
        }
        None => Vec::new(),
    };

    let mut urls = Vec::new();

    for sitemap in sitemaps {
        let Some(channel) = channel else { break };

        let files = sitemap
            .additional
            .as_ref()
            .and_then(|additional| {
                additional["channels"][channel.id.to_string()]["sitemaps"]
                    .as_array()
                    .cloned()
            })
            .unwrap_or_default();

        for file in files {
            let file = php_string(&file);

            if disk.exists(&file).await? {
                urls.push(format!("{base_url}/storage/{}", file.trim_start_matches('/')));
            }
        }
    }

    if let Some(channel) = channel {
        let code = &channel.code;
        if laravel::db::query!(
            "SELECT EXISTS(SELECT 1 FROM blog_public_posts WHERE channel={code} AND link_mode='article')"
        )
        .scalar::<bool>()
        .await?
            == Some(true)
        {
            urls.push(format!("{base_url}/sitemap-blog.xml"));
        }
    }
    Ok(render_sitemap_index(&urls)
        .into_response()
        .with_headers([("content-type", "text/xml; charset=UTF-8".to_owned())]))
}

pub async fn blog() -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;
    let base = channel_base_url(Some(channel));
    let code = &channel.code;
    let rows=laravel::db::query!("SELECT locale,slug,canonical FROM blog_public_posts WHERE channel={code} AND link_mode='article' ORDER BY locale,id").select().await?;
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    for row in rows {
        let canonical: String = row.try_get("canonical")?;
        let url = if canonical.is_empty() {
            format!(
                "{base}{}",
                crate::blog::article_path(&row.try_get::<String>("locale")?, &row.try_get::<String>("slug")?)
            )
        } else {
            canonical
        };
        xml.push_str(&format!("<url><loc>{}</loc></url>", php::e(&url)));
    }
    xml.push_str("</urlset>");
    Ok(xml
        .into_response()
        .with_header("content-type", "application/xml; charset=utf-8"))
}

fn php_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// `shop.robots`.
pub async fn robots() -> laravel::Result<Response> {
    let core = core::load().await?;
    let base_url = channel_base_url(core.current_channel());

    let lines = [
        "User-agent: *".to_owned(),
        "Disallow:".to_owned(),
        String::new(),
        "Content-Signal: search=yes, ai-train=no, ai-input=no".to_owned(),
        format!("Sitemap: {base_url}/sitemap.xml"),
        String::new(),
    ];

    Ok(lines
        .join("\n")
        .into_response()
        .with_headers([("content-type", "text/plain; charset=UTF-8".to_owned())]))
}
