//! Port of `packages/Webkul/CMS/src/Repositories/PageRepository.php`: content pages saved with
//! their translations (`Astrotomic\Translatable`) and channels.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value};

use crate::models::cms::{Page, PageTranslation};
use crate::support::core;
use crate::support::core::repositories::fill;
use crate::support::core::repositories::{RepositoryEntityCreated, RepositoryEntityDeleted, RepositoryEntityUpdated};
use crate::support::translator;

const REPOSITORY: &str = "Webkul\\CMS\\Repositories\\PageRepository";

/// `Page::$translatedAttributes`.
const TRANSLATED: [&str; 7] = [
    "content",
    "meta_description",
    "meta_title",
    "page_title",
    "meta_keywords",
    "html_content",
    "url_key",
];

/// `PageTranslation::$fillable`, less the keys the translation relation sets.
const TRANSLATION_FILLABLE: [&str; 6] = [
    "page_title",
    "url_key",
    "html_content",
    "meta_title",
    "meta_description",
    "meta_keywords",
];

/// The channel ids a request lists under `channels`.
fn channel_ids(data: &Map<String, Value>) -> Vec<u32> {
    data.get("channels")
        .and_then(Value::as_array)
        .map(|ids| {
            ids.iter()
                .filter_map(|id| match id {
                    Value::Number(number) => number.as_u64(),
                    Value::String(text) => text.trim().parse().ok(),
                    _ => None,
                })
                .filter_map(|id| u32::try_from(id).ok())
                .collect()
        })
        .unwrap_or_default()
}

/// `str_replace('=&gt;', '=>', $data[$locale]['html_content'])`.
fn unescape_arrows(translation: &mut Map<String, Value>) {
    let html_content = match translation.get("html_content") {
        Some(Value::String(html_content)) => html_content.replace("=&gt;", "=>"),
        Some(Value::Null) | None => String::new(),
        Some(other) => crate::support::core::config::display(other),
    };

    translation.insert("html_content".to_owned(), Value::String(html_content));
}

/// `Translatable::fill($data)` then `saveTranslations()`: each locale's translation of the page
/// is updated, or created when it has none. A translated attribute on its own belongs to the
/// current locale.
async fn save_translations(page_id: u32, data: &Map<String, Value>) -> laravel::Result<()> {
    let locales: Vec<String> = core::current()
        .all_locales()
        .iter()
        .map(|locale| locale.code.clone())
        .collect();
    let current = translator::locale();

    let mut by_locale: Vec<(String, Map<String, Value>)> = Vec::new();

    let mut assign = |locale: &str, attribute: &str, value: &Value| {
        if !TRANSLATION_FILLABLE.contains(&attribute) {
            return;
        }

        let index = match by_locale.iter().position(|(code, _)| code == locale) {
            Some(index) => index,
            None => {
                by_locale.push((locale.to_owned(), Map::new()));
                by_locale.len() - 1
            }
        };

        by_locale[index].1.insert(attribute.to_owned(), value.clone());
    };

    for (key, value) in data {
        if locales.contains(key) {
            if let Some(attributes) = value.as_object() {
                for (attribute, value) in attributes {
                    assign(key, attribute, value);
                }
            }
        } else if TRANSLATED.contains(&key.as_str()) {
            assign(&current, key, value);
        }
    }

    for (locale, attributes) in by_locale {
        let values = attributes.iter().fold(Values::new(), |values, (attribute, value)| {
            fill::set(values, attribute, value)
        });

        let existing = db::table("cms_page_translations")
            .filter(col("cms_page_id").eq(page_id))
            .filter(col("locale").eq(locale.as_str()))
            .exists()
            .await?;

        if existing {
            db::table("cms_page_translations")
                .filter(col("cms_page_id").eq(page_id))
                .filter(col("locale").eq(locale.as_str()))
                .update(values)
                .await?;
        } else {
            db::table("cms_page_translations")
                .insert(values.set("cms_page_id", page_id).set("locale", locale.as_str()))
                .await?;
        }
    }

    Ok(())
}

/// Port of `PageRepository::create`: the page's attributes given on their own are its
/// translation in every locale, saved with its channels.
pub async fn create(data: &Value) -> laravel::Result<Page> {
    let mut data = data.as_object().cloned().unwrap_or_default();

    let locales: Vec<String> = core::current()
        .all_locales()
        .iter()
        .map(|locale| locale.code.clone())
        .collect();

    for locale in &locales {
        let mut translation = data.get(locale).and_then(Value::as_object).cloned().unwrap_or_default();

        for attribute in TRANSLATED {
            if let Some(value) = data.get(attribute).filter(|value| !value.is_null()) {
                translation.insert(attribute.to_owned(), value.clone());
            }
        }

        unescape_arrows(&mut translation);

        data.insert(locale.clone(), Value::Object(translation));
    }

    let values = match data.get("layout") {
        Some(layout) => fill::set(Values::new(), "layout", layout),
        None => Values::new(),
    };

    let id = db::table("cms_pages")
        .insert_get_id(
            values
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u32::try_from(id).unwrap_or_default();

    save_translations(id, &data).await?;

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let page = Page::find_or_fail(id).await?;

    page.channels().sync(channel_ids(&data)).await?;

    Ok(page)
}

/// Port of `PageRepository::update`: the locale's translation of the page, and its channels.
pub async fn update(data: &Value, id: u32) -> laravel::Result<Page> {
    db::transaction(async |_| update_with_versions(data, id).await).await
}

async fn update_with_versions(data: &Value, id: u32) -> laravel::Result<Page> {
    let mut data = data.as_object().cloned().unwrap_or_default();
    super::versions::lock_page(id).await?;

    let locale = data
        .get("locale")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(translator::locale);

    let mut translation = data
        .get(&locale)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    unescape_arrows(&mut translation);
    super::versions::observe(id, &locale).await?;
    data.insert(locale.clone(), Value::Object(translation));

    // `fill()` of the page: only `layout` is its own, the rest are translations.
    if let Some(layout) = data.get("layout") {
        db::table("cms_pages")
            .filter(col("id").eq(id))
            .update(fill::set(Values::new(), "layout", layout).set("updated_at", laravel::now()))
            .await?;
    }

    save_translations(id, &data).await?;

    super::versions::observe(id, &locale).await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    let page = Page::find_or_fail(id).await?;

    page.channels().sync(channel_ids(&data)).await?;

    Ok(page)
}

/// `PageRepository::delete($id)`: its translations and channels go with it by their foreign
/// keys' `ON DELETE CASCADE`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    Page::find_or_fail(id).await?.delete().await?;

    RepositoryEntityDeleted {
        repository: REPOSITORY,
        id: id.into(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// Port of `PageRepository::isUrlKeyUnique`: no other page has the URL key in any locale.
pub async fn is_url_key_unique(id: u32, url_key: &str) -> laravel::Result<bool> {
    let exists = db::table("cms_page_translations")
        .filter(col("cms_page_id").ne(id))
        .filter(col("url_key").eq(url_key))
        .exists()
        .await?;

    Ok(!exists)
}

/// `whereHas('channels', ...)->whereTranslation('url_key', $urlKey)->first()`, as
/// `Shop\PageController::view` queries the repository: the page of the URL key on the channel.
pub async fn find_by_url_key_in_channel(url_key: &str, channel_id: u32) -> laravel::Result<Option<Page>> {
    let page_ids: Vec<u32> = db::table("cms_page_channels")
        .filter(col("channel_id").eq(channel_id))
        .pluck("cms_page_id")
        .await?;

    let translation = PageTranslation::query()
        .filter(PageTranslation::url_key.eq(url_key))
        .filter(PageTranslation::cms_page_id.is_in(page_ids))
        .order_by(PageTranslation::cms_page_id)
        .first()
        .await?;

    match translation {
        Some(translation) => Ok(Some(Page::find_or_fail(translation.cms_page_id).await?)),
        None => Ok(None),
    }
}

/// The page as its edit page reads `$page`: its columns, its translations and its channels.
pub async fn view_data(id: u32) -> laravel::Result<Value> {
    let mut page = Page::find_or_fail(id).await?;

    page.load(Page::translations).await?;
    page.load(Page::channels).await?;

    Ok(serde_json::to_value(&page)?)
}
