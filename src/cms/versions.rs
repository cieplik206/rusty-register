//! Version history for a translation. Only publishing changes the live CMS table.
use laravel::db;
use laravel::model::{create, model, update};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::cms::{Page, PageTranslation};
use crate::models::core::{Channel, Locale};

#[model(table = "cms_page_versions")]
pub struct PageVersion {
    pub id: u32,
    pub cms_page_id: u32,
    pub locale: String,
    pub number: u32,
    pub status: String,
    pub content: Value,
    pub published_at: Option<Timestamp>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Content {
    pub page_title: String,
    pub url_key: String,
    pub html_content: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub meta_keywords: Option<String>,
}

impl From<PageTranslation> for Content {
    fn from(t: PageTranslation) -> Self {
        Self {
            page_title: t.page_title,
            url_key: t.url_key,
            html_content: t.html_content,
            meta_title: t.meta_title,
            meta_description: t.meta_description,
            meta_keywords: t.meta_keywords,
        }
    }
}

pub(super) async fn lock_page(id: u32) -> laravel::Result<Page> {
    Page::query()
        .filter(Page::id.eq(id))
        .lock_for_update()
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))
}

async fn live(id: u32, locale: &str) -> laravel::Result<Option<PageVersion>> {
    PageVersion::query()
        .filter(PageVersion::cms_page_id.eq(id) & PageVersion::locale.eq(locale) & PageVersion::status.eq("published"))
        .first()
        .await
}

pub async fn history(id: u32, locale: &str) -> laravel::Result<Vec<PageVersion>> {
    PageVersion::query()
        .filter(PageVersion::cms_page_id.eq(id) & PageVersion::locale.eq(locale))
        .order_by(PageVersion::number.desc())
        .get()
        .await
}

async fn next_number(id: u32, locale: &str) -> laravel::Result<u32> {
    Ok(PageVersion::query()
        .filter(PageVersion::cms_page_id.eq(id) & PageVersion::locale.eq(locale))
        .order_by(PageVersion::number.desc())
        .first()
        .await?
        .map_or(1, |v| v.number + 1))
}

pub(super) async fn archive(id: u32, locale: &str) -> laravel::Result<()> {
    update!(PageVersion::query().filter(PageVersion::cms_page_id.eq(id) & PageVersion::locale.eq(locale) & PageVersion::status.eq("published")) {status:"archived"}).await?;
    Ok(())
}

/// Capture translations made by the regular CMS editor or the installer. Caller holds the page lock.
pub(super) async fn observe(id: u32, locale: &str) -> laravel::Result<Option<PageVersion>> {
    let translation = PageTranslation::query()
        .filter(PageTranslation::cms_page_id.eq(id) & PageTranslation::locale.eq(locale))
        .first()
        .await?;
    let Some(translation) = translation else {
        return Ok(None);
    };
    let content = serde_json::json!(Content::from(translation));
    if let Some(current) = live(id, locale).await?
        && current.content == content
    {
        return Ok(Some(current));
    }
    archive(id, locale).await?;
    let number = next_number(id, locale).await?;
    Ok(Some(
        create!(PageVersion {
            cms_page_id: id,
            locale: locale,
            number: number,
            status: "published",
            content: content,
            published_at: laravel::now()
        })
        .await?,
    ))
}

/// Public reads are restricted to locales and CMS pages attached to the channel.
pub async fn published(page_id: u32, channel_id: u32, locale: &str) -> laravel::Result<Option<PageVersion>> {
    let Some(channel) = Channel::find(channel_id).await? else {
        return Ok(None);
    };
    if !channel
        .locales()
        .query()
        .filter(Locale::code.eq(locale))
        .exists()
        .await?
    {
        return Ok(None);
    }
    if !db::table("cms_page_channels")
        .filter(db::col("cms_page_id").eq(page_id) & db::col("channel_id").eq(channel_id))
        .exists()
        .await?
    {
        return Ok(None);
    }
    if let Some(v) = live(page_id, locale).await? {
        return Ok(Some(v));
    }
    db::transaction(async |_| {
        lock_page(page_id).await?;
        observe(page_id, locale).await
    })
    .await
}

/// Creates an immutable draft. The editor keeps its id until the draft is published.
pub async fn draft(id: u32, locale: &str, mut content: Content) -> laravel::Result<PageVersion> {
    if !Locale::query().filter(Locale::code.eq(locale)).exists().await?
        || content.page_title.trim().is_empty()
        || content.page_title.chars().count() > 255
        || content.url_key.trim().is_empty()
        || content.url_key.chars().count() > 255
        || content.url_key.contains(['/', '?', '#'])
    {
        return Err(laravel::abort(422));
    }
    content.html_content = content
        .html_content
        .map(|c| crate::support::core::clean_content::clean_content(&c));
    db::transaction(async |_| {
        lock_page(id).await?;
        observe(id, locale).await?;
        let number = next_number(id, locale).await?;
        create!(PageVersion {
            cms_page_id: id,
            locale: locale,
            number: number,
            status: "draft",
            content: serde_json::json!(content)
        })
        .await
    })
    .await
}

/// Publishing a stale draft must not silently overwrite a newer publication.
pub async fn publish(id: u32, draft_id: u32) -> laravel::Result<PageVersion> {
    let (version, page) = db::transaction(async |_| {
        let page = lock_page(id).await?;
        let v = PageVersion::find_or_fail(draft_id).await?;
        if v.cms_page_id != id {
            return Err(laravel::abort(404));
        }
        if v.status == "published" {
            return Ok((v, page));
        }
        if v.status != "draft" || live(id, &v.locale).await?.is_some_and(|p| p.number > v.number) {
            return Err(laravel::abort(409));
        }
        let content: Content = serde_json::from_value(v.content.clone()).map_err(|_| laravel::abort(422))?;
        if !super::pages::is_url_key_unique(id, &content.url_key).await? {
            return Err(laravel::abort(422));
        }
        let values = db::Values::new()
            .set("page_title", content.page_title)
            .set("url_key", content.url_key)
            .set("html_content", content.html_content)
            .set("meta_title", content.meta_title)
            .set("meta_keywords", content.meta_keywords)
            .set("meta_description", content.meta_description);
        let translation = || {
            db::table("cms_page_translations")
                .filter(db::col("cms_page_id").eq(id) & db::col("locale").eq(v.locale.as_str()))
        };
        if translation().exists().await? {
            translation().update(values).await?;
        } else {
            db::table("cms_page_translations")
                .insert(values.set("cms_page_id", id).set("locale", v.locale.as_str()))
                .await?;
        }
        archive(id, &v.locale).await?;
        update!(PageVersion::query().filter(PageVersion::id.eq(v.id)) {status:"published",published_at:laravel::now()})
            .await?;
        Ok((PageVersion::find_or_fail(v.id).await?, page))
    })
    .await?;
    super::events::PageUpdated { page }.dispatch().await?;
    Ok(version)
}
