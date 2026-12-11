//! What `spatie/laravel-sitemap` writes: a sitemap of URLs (`Sitemap`) and the index of a
//! channel's sitemaps (`SitemapIndex`), as its Blade templates render them.

use laravel::time::Timestamp;

use crate::support::php::e;

/// `Spatie\Sitemap\Tags\Url`: a page's address and when it last changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    pub loc: String,
    pub last_modified: Option<Timestamp>,
}

impl Url {
    /// `Url::create($url)`.
    pub fn create(loc: impl Into<String>) -> Self {
        Self {
            loc: loc.into(),
            last_modified: None,
        }
    }

    /// `setLastModificationDate($date)`.
    pub fn last_modified(mut self, timestamp: Option<Timestamp>) -> Self {
        self.last_modified = timestamp;
        self
    }
}

/// `$date->format(DateTime::ATOM)`.
fn atom(timestamp: Timestamp) -> String {
    timestamp
        .in_tz("UTC")
        .map(|time| time.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string())
        .unwrap_or_default()
}

/// `Sitemap::create()`, its tags added (repeats skipped, as `add` skips a tag it holds) and
/// rendered by `sitemap::sitemap`.
pub fn sitemap(urls: &[Url]) -> String {
    let mut tags: Vec<&Url> = Vec::new();
    for url in urls {
        if !tags.contains(&url) {
            tags.push(url);
        }
    }

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(
        "<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\" xmlns:video=\"http://www.google.com/schemas/sitemap-video/1.1\" xmlns:news=\"http://www.google.com/schemas/sitemap-news/0.9\">\n",
    );

    for tag in tags {
        xml.push_str("    <url>\n");
        if !tag.loc.is_empty() {
            xml.push_str(&format!("    <loc>{}</loc>\n", e(&tag.loc)));
        }
        if let Some(timestamp) = tag.last_modified {
            xml.push_str(&format!("    <lastmod>{}</lastmod>\n", atom(timestamp)));
        }
        xml.push_str("    </url>\n");
    }

    xml.push_str("</urlset>\n");
    xml
}

/// `SitemapIndex::create()` of the sitemaps at these URLs, rendered by `sitemap::sitemapIndex/index`.
pub fn sitemap_index(urls: &[String]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");

    let mut seen: Vec<&String> = Vec::new();
    for url in urls {
        if seen.contains(&url) {
            continue;
        }
        seen.push(url);

        xml.push_str("    <sitemap>\n");
        if !url.is_empty() {
            xml.push_str(&format!("        <loc>{}</loc>\n", e(url)));
        }
        xml.push_str("    </sitemap>\n");
    }

    xml.push_str("</sitemapindex>\n");
    xml
}
