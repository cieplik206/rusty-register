//! Port of `Webkul\Theme\Repositories\SectionRepository`: the sections of a channel's theme, their
//! pending (draft) edits, publishing and discarding them, and their uploaded media.

use std::collections::BTreeMap;
use std::time::UNIX_EPOCH;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::time::Timestamp;
use serde_json::{Map, Value, json};

use super::SectionTypeEnum;
use super::section_schema;
use crate::http::validation::detected_mime_type;
use crate::image_cache;
use crate::models::theme::{Section, SectionTranslation};
use crate::support::{core, theme_storage, translator};

/// `SectionRepository::PREVIEWING`: the request attribute that marks a storefront request as the
/// editor's preview.
pub const PREVIEWING: &str = "appearance_previewing";

/// `SectionRepository::UNSAVED_UPLOAD_GRACE_MINUTES`: how long an upload no draft names yet is
/// kept, as the editor may still be saving the draft that names it.
pub const UNSAVED_UPLOAD_GRACE_MINUTES: i64 = 5;

/// A section's translated attributes as a page reads them: those of the requested locale, else
/// of the fallback one (`$section->translate($locale)` with Astrotomic's fallback).
#[derive(Debug, Clone, PartialEq)]
pub struct TranslatedOptions {
    pub locale: String,
    pub options: Option<Value>,
    pub draft_options: Option<Value>,
}

/// `$this->find($id)`.
pub async fn find(id: u32) -> laravel::Result<Option<Section>> {
    Section::query().filter(Section::id.eq(id)).first().await
}

/// `$this->findOrFail($id)`.
pub async fn find_or_fail(id: u32) -> laravel::Result<Section> {
    Section::find_or_fail(id).await
}

/// `$section->translations`.
pub async fn translations(section_id: u32) -> laravel::Result<Vec<SectionTranslation>> {
    SectionTranslation::query()
        .filter(SectionTranslation::section_id.eq(section_id))
        .order_by(SectionTranslation::id)
        .get()
        .await
}

/// `$section->translate($locale)`: the section's translation in exactly that locale.
pub async fn translate(section_id: u32, locale: &str) -> laravel::Result<Option<SectionTranslation>> {
    SectionTranslation::query()
        .filter(SectionTranslation::section_id.eq(section_id))
        .filter(SectionTranslation::locale.eq(locale))
        .first()
        .await
}

/// `$section->translateOrNew($locale)->$attribute = $value; $section->save()`.
async fn save_translation(section_id: u32, locale: &str, attribute: &str, value: Value) -> laravel::Result<()> {
    let mut row = create!(SectionTranslation { .. });

    row = match attribute {
        "draft_options" => row.draft_options(Some(value)),
        _ => row.options(Some(value)),
    };

    SectionTranslation::update_or_create(
        SectionTranslation::section_id.eq(section_id) & SectionTranslation::locale.eq(locale),
        row,
    )
    .await?;

    Ok(())
}

/// The images posted beside the legacy section form, keyed by the option they belong to.
pub type OptionImages = BTreeMap<String, UploadedFile>;

/// Port of `SectionRepository::update`: the section's columns, and its options in the requested
/// locale, cleaned through its type. Image carousels and services take their options from the
/// legacy form through [`upload_image`], with `input` the whole request and `images` its uploads.
pub async fn update(
    mut data: Map<String, Value>,
    id: u32,
    input: &Map<String, Value>,
    images: &OptionImages,
) -> laravel::Result<Section> {
    let locale = core::current().requested_locale_code();

    let r#type = data.get("type").map(php_string).unwrap_or_default();

    let with_uploads = [
        SectionTypeEnum::ImageCarousel.value(),
        SectionTypeEnum::ServicesContent.value(),
    ]
    .contains(&r#type.as_str());

    let theme_code = data.get("theme_code").filter(|code| !code.is_null()).map(php_string);

    if !with_uploads
        && let Some(Value::Object(translated)) = data.get_mut(&locale)
        && let Some(options) = translated
            .get_mut("options")
            .filter(|options| options.is_array() || options.is_object())
    {
        *options = sanitize_options(Some(&r#type), options.take(), theme_code.as_deref());
    }

    if with_uploads && let Some(Value::Object(translated)) = data.get_mut(&locale) {
        translated.remove("options");
    }

    let section = fill(id, &data).await?;

    if with_uploads {
        upload_image(input, images, &section).await?;
    }

    purge_unreferenced_media(&section, None).await?;

    Ok(section)
}

/// `parent::update($data, $id)`: the fillable columns, and the translated attributes of every
/// locale the data holds an array for.
async fn fill(id: u32, data: &Map<String, Value>) -> laravel::Result<Section> {
    let mut section = find_or_fail(id).await?;

    let mut pending = section.update();

    if let Some(value) = data.get("type") {
        pending = pending.r#type(php_string(value));
    }

    if let Some(value) = data.get("name") {
        pending = pending.name(php_string(value));
    }

    if let Some(value) = data.get("sort_order").and_then(php_int) {
        pending = pending.sort_order(value as i32);
    }

    if let Some(value) = data.get("status") {
        pending = pending.status(php_bool(value));
    }

    if let Some(value) = data.get("draft_status") {
        pending = pending.draft_status(if value.is_null() { None } else { Some(php_bool(value)) });
    }

    if let Some(value) = data.get("draft_sort_order") {
        pending = pending.draft_sort_order(php_int(value).map(|order| order as i32));
    }

    if let Some(value) = data.get("channel_id").and_then(php_int) {
        pending = pending.channel_id(value as u32);
    }

    if let Some(value) = data.get("theme_code") {
        pending = pending.theme_code(if value.is_null() { None } else { Some(php_string(value)) });
    }

    pending.await?;

    let locales: Vec<String> = core::current()
        .all_locales()
        .iter()
        .map(|locale| locale.code.clone())
        .collect();

    for (key, value) in data {
        let Value::Object(attributes) = value else {
            continue;
        };

        if !locales.contains(key) {
            continue;
        }

        for attribute in ["options", "draft_options"] {
            if let Some(value) = attributes.get(attribute) {
                save_translation(section.id, key, attribute, value.clone()).await?;
            }
        }
    }

    section.refresh().await?;

    Ok(section)
}

/// Port of `SectionRepository::massUpdateStatus`: how many of the sections were given the status.
pub async fn mass_update_status(status: bool, section_ids: &[u32]) -> laravel::Result<u64> {
    Section::query()
        .filter(Section::id.is_in(section_ids.to_vec()))
        .update()
        .status(status)
        .await
}

/// Port of `SectionRepository::uploadImage`: the slides and services the legacy section form
/// posts, each new image stored as webp under the section's directory, the deleted slides'
/// images removed.
pub async fn upload_image(input: &Map<String, Value>, images: &OptionImages, section: &Section) -> laravel::Result<()> {
    let locale = core::current().requested_locale_code();

    let translated = input.get(&locale);

    if let Some(deleted) = translated.and_then(|translated| translated.get("deleted_sliders")) {
        for slider in php_values(deleted) {
            if let Some(path) = theme_storage::normalize(slider.get("image").and_then(Value::as_str)) {
                storage::delete(&path).await?;
            }
        }
    }

    let posted = translated.and_then(|translated| translated.get("options"));

    if posted.is_none() && images.is_empty() {
        return Ok(());
    }

    let mut entries: BTreeMap<String, Value> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();

    match posted {
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                order.push(index.to_string());
                entries.insert(index.to_string(), item.clone());
            }
        }
        Some(Value::Object(items)) => {
            for (key, item) in items {
                order.push(key.clone());
                entries.insert(key.clone(), item.clone());
            }
        }
        _ => {}
    }

    for key in images.keys() {
        if !order.contains(key) {
            order.push(key.clone());
        }
    }

    let mut services: Vec<Value> = Vec::new();
    let mut slides: Vec<Value> = Vec::new();

    for key in order {
        let image = entries.get(&key).cloned().unwrap_or_else(|| json!({}));

        if image.get("service_icon").is_some_and(|icon| !icon.is_null()) {
            services.push(json!({
                "service_icon": image["service_icon"],
                "description": image.get("description").cloned().unwrap_or(Value::Null),
                "title": image.get("title").cloned().unwrap_or(Value::Null),
            }));
        } else if let Some(file) = images.get(&key) {
            let path = format!("{}/{}.webp", media_directory(section), laravel::str::random(40));

            let encoded = image_cache::to_webp(&file.bytes().await?)?;

            storage::put(&path, encoded).await?;
            crate::image_cache::controller::prepare(&path).await?;

            slides.push(json!({
                "image": path,
                "starts_at": image.get("starts_at"),
                "ends_at": image.get("ends_at"),
                "link": image.get("link").cloned().unwrap_or(Value::Null),
                "title": image.get("title").cloned().unwrap_or(Value::Null),
            }));
        } else {
            slides.push(image);
        }
    }

    let mut options = Map::new();

    if !services.is_empty() {
        options.insert("services".to_owned(), Value::Array(services));
    }

    if !slides.is_empty() {
        options.insert("images".to_owned(), Value::Array(slides));
    }

    let mut options = Value::Object(options);
    if section.r#type == Section::IMAGE_CAROUSEL {
        super::slide_schedule::prepare(&mut options)?;
    }
    let options = sanitize_options(Some(&section.r#type), options, section.theme_code.as_deref());

    save_translation(section.id, &locale, "options", options).await
}

/// Port of `SectionRepository::saveDraft`: the unpublished options of the section in a locale,
/// shaped for storage and cleaned through its type.
pub async fn save_draft(id: u32, locale: &str, options: Value) -> laravel::Result<Section> {
    let section = find_or_fail(id).await?;

    let options = match section.type_instance() {
        Some(r#type) => r#type.prepare_for_storage(options),
        None => options,
    };

    let mut options = options;
    if section.r#type == Section::IMAGE_CAROUSEL {
        super::slide_schedule::prepare(&mut options)?;
    }
    let options = sanitize_options(Some(&section.r#type), options, section.theme_code.as_deref());

    save_translation(section.id, locale, "draft_options", options).await?;

    let grace = laravel::now().timestamp() - laravel::time::SignedDuration::from_mins(UNSAVED_UPLOAD_GRACE_MINUTES);

    purge_unreferenced_media(&section, Some(grace)).await?;

    Ok(section)
}

/// Port of `SectionRepository::saveStatusDraft`: the section's new on or off state, held until it
/// is published, or no pending state when it matches the live one.
pub async fn save_status_draft(id: u32, status: bool) -> laravel::Result<Section> {
    let mut section = find_or_fail(id).await?;

    let draft = if status == section.status { None } else { Some(status) };

    update!(section { draft_status: draft }).await?;

    section.refresh().await?;

    Ok(section)
}

/// Port of `SectionRepository::saveOrderDraft`: the new order of the sections, held until it is
/// published.
pub async fn save_order_draft(section_ids: &[u32]) -> laravel::Result<()> {
    let mut sections = Section::query()
        .filter(Section::id.is_in(section_ids.to_vec()))
        .get()
        .await?;

    close_order_gaps(&mut sections).await?;

    for (position, id) in section_ids.iter().enumerate() {
        let Some(section) = sections.iter_mut().find(|section| section.id == *id) else {
            continue;
        };

        let order = position as i32 + 1;

        let draft = if order == section.sort_order { None } else { Some(order) };

        update!(section {
            draft_sort_order: draft
        })
        .await?;
    }

    Ok(())
}

/// Port of `SectionRepository::hasDraft`: whether the section has a pending status, order or
/// options edit in any locale.
pub async fn has_draft(section: &Section) -> laravel::Result<bool> {
    if section.draft_status.is_some() || section.draft_sort_order.is_some() {
        return Ok(true);
    }

    Ok(translations(section.id)
        .await?
        .iter()
        .any(|translation| translation.draft_options.is_some()))
}

/// Port of `SectionRepository::publishDraft`: moves the section's pending status, order and
/// options of every locale onto what the storefront renders, and deletes the uploads the
/// published options no longer name.
pub async fn publish_draft(id: u32) -> laravel::Result<Section> {
    let mut section = find_or_fail(id).await?;

    for mut translation in translations(section.id).await? {
        let Some(draft) = translation.draft_options.clone() else {
            continue;
        };

        let mut draft = draft;
        if section.r#type == Section::IMAGE_CAROUSEL {
            super::slide_schedule::prepare(&mut draft)?;
        }
        let options = sanitize_options(Some(&section.r#type), draft, section.theme_code.as_deref());

        update!(translation {
            options: Some(options),
            draft_options: None::<Value>,
        })
        .await?;
    }

    let status = section.draft_status.unwrap_or(section.status);
    let sort_order = section.draft_sort_order.unwrap_or(section.sort_order);

    update!(section {
        status: status,
        sort_order: sort_order,
        draft_status: None::<bool>,
        draft_sort_order: None::<i32>,
    })
    .await?;

    purge_unreferenced_media(&section, None).await?;

    section.refresh().await?;

    Ok(section)
}

/// Port of `SectionRepository::discardDraft`: throws away every pending edit of the section.
pub async fn discard_draft(id: u32) -> laravel::Result<Section> {
    let mut section = find_or_fail(id).await?;

    for mut translation in translations(section.id).await? {
        if translation.draft_options.is_none() {
            continue;
        }

        update!(translation {
            draft_options: None::<Value>
        })
        .await?;
    }

    update!(section {
        draft_status: None::<bool>,
        draft_sort_order: None::<i32>,
    })
    .await?;

    purge_unreferenced_media(&section, None).await?;

    section.refresh().await?;

    Ok(section)
}

/// Port of `SectionRepository::draftedSections`: the sections of a theme's channel holding a
/// change.
pub async fn drafted_sections(channel_id: u32, theme_code: &str) -> laravel::Result<Vec<Section>> {
    let mut drafted = Vec::new();

    for section in of_theme(channel_id, theme_code).await? {
        if has_draft(&section).await? {
            drafted.push(section);
        }
    }

    Ok(drafted)
}

/// Port of `SectionRepository::publishDrafts`: every given section's drafts published in one
/// transaction, as ordering is relative across the set.
pub async fn publish_drafts(sections: Vec<Section>) -> laravel::Result<Vec<Section>> {
    if sections.is_empty() {
        return Ok(sections);
    }

    db::transaction(async |_| {
        let mut published = Vec::with_capacity(sections.len());

        for section in &sections {
            published.push(publish_draft(section.id).await?);
        }

        Ok(published)
    })
    .await
}

/// Port of `SectionRepository::discardDrafts`: every given section's drafts thrown away in one
/// transaction.
pub async fn discard_drafts(sections: Vec<Section>) -> laravel::Result<Vec<Section>> {
    if sections.is_empty() {
        return Ok(sections);
    }

    db::transaction(async |_| {
        let mut discarded = Vec::with_capacity(sections.len());

        for section in &sections {
            discarded.push(discard_draft(section.id).await?);
        }

        Ok(discarded)
    })
    .await
}

/// Port of `SectionRepository::isPreviewing`: whether the page being rendered is the appearance
/// preview, a mark only the preview's handler sets on its own request.
pub fn is_previewing() -> bool {
    laravel::context::get_hidden::<bool>(PREVIEWING).unwrap_or(false)
}

/// `request()->attributes->set(SectionRepository::PREVIEWING, true)`.
pub fn mark_previewing() {
    laravel::context::add_hidden(PREVIEWING, true);
}

/// Port of `SectionRepository::getRenderable`: the live sections of a channel's theme, in their
/// published order.
pub async fn get_renderable(channel_id: u32, theme_code: &str) -> laravel::Result<Vec<Section>> {
    live(channel_id, theme_code, None).await
}

/// Port of `SectionRepository::findAllOfType`: the sections of a type a channel shows, in render
/// order, each with the translation the page reads its options from, drafted while previewing.
pub async fn find_all_of_type(
    r#type: &str,
    channel_id: u32,
    theme_code: &str,
    locale: &str,
) -> laravel::Result<Vec<(Section, TranslatedOptions)>> {
    if is_previewing() {
        return drafted(channel_id, theme_code, Some(r#type), locale).await;
    }

    let sections = live(channel_id, theme_code, Some(r#type)).await?;

    with_translations(sections, locale).await
}

/// Port of `SectionRepository::findOneOfType`: the first section of a type a channel shows.
pub async fn find_one_of_type(
    r#type: &str,
    channel_id: u32,
    theme_code: &str,
    locale: &str,
) -> laravel::Result<Option<(Section, TranslatedOptions)>> {
    Ok(find_all_of_type(r#type, channel_id, theme_code, locale)
        .await?
        .into_iter()
        .next())
}

/// Port of `SectionRepository::getDraftedForPreview`: the sections the preview renders, in their
/// pending order and status, each with its translation in `locale` holding the pending options
/// where there are any (the fallback locale's when it has none in `locale`).
pub async fn get_drafted_for_preview(
    channel_id: u32,
    theme_code: &str,
    locale: &str,
) -> laravel::Result<Vec<(Section, TranslatedOptions)>> {
    drafted(channel_id, theme_code, None, locale).await
}

/// Port of `SectionRepository::duplicate`: a copy of the section with its translated options,
/// directly below it, off and held back until it is published.
pub async fn duplicate(id: u32) -> laravel::Result<Section> {
    let section = find_or_fail(id).await?;

    make_room_below(&section).await?;

    let name = format!(
        "{} {}",
        section.name,
        translator::trans("admin::app.appearance.sections.index.copy-suffix", &[])
    );

    let copy = create!(Section {
        name: name,
        sort_order: section.sort_order + 1,
        status: false,
        draft_status: Some(true),
        draft_sort_order: None::<i32>,
        ..section.replicate()
    })
    .await?;

    for translation in translations(section.id).await? {
        create!(SectionTranslation {
            section_id: copy.id,
            locale: translation.locale,
            options: translation.options,
            draft_options: translation.draft_options,
        })
        .await?;
    }

    Ok(copy)
}

/// Port of `SectionRepository::reorder`: the sections numbered in the given order.
pub async fn reorder(section_ids: &[u32]) -> laravel::Result<()> {
    for (position, id) in section_ids.iter().enumerate() {
        let mut section = find_or_fail(*id).await?;

        update!(section {
            sort_order: position as i32 + 1
        })
        .await?;
    }

    Ok(())
}

/// Port of `SectionRepository::storeImage`: an uploaded image stored as webp against the section,
/// returning its path on the disk.
pub async fn store_image(id: u32, file: &UploadedFile) -> laravel::Result<String> {
    let section = find_or_fail(id).await?;

    let path = format!("{}/{}.webp", media_directory(&section), laravel::str::random(40));

    storage::put(&path, image_cache::to_webp(&file.bytes().await?)?).await?;
    crate::image_cache::controller::prepare(&path).await?;

    Ok(path)
}

/// `UploadedFile::extension()` for a video: the extension Symfony's MIME map gives its type.
fn video_extension(mime_type: &str) -> &str {
    match mime_type {
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/ogg" => "ogv",
        "video/quicktime" => "mov",
        other => other.trim_start_matches("video/"),
    }
}

/// What [`store_media`] stored: its path on the disk and whether it is an `image` or a `video`.
pub struct StoredMedia {
    pub path: String,
    pub r#type: &'static str,
}

/// Port of `SectionRepository::storeMedia`: an image stored as webp, or a video as it was
/// uploaded, against the section.
pub async fn store_media(id: u32, file: &UploadedFile) -> laravel::Result<StoredMedia> {
    let section = find_or_fail(id).await?;

    let mime_type = detected_mime_type(file).await?;

    if !mime_type.starts_with("video/") {
        return Ok(StoredMedia {
            path: store_image(section.id, file).await?,
            r#type: "image",
        });
    }

    let name = format!("{}.{}", laravel::str::random(40), video_extension(&mime_type));

    let path = storage::put_file_as(&media_directory(&section), file, &name).await?;

    Ok(StoredMedia { path, r#type: "video" })
}

/// Port of `SectionRepository::delete`: deletes the section; its translations go with it and its
/// media directory is removed by the model's `deleting` hook.
pub async fn delete(id: u32) -> laravel::Result<()> {
    find_or_fail(id).await?.delete().await?;

    Ok(())
}

/// The sections of a channel's theme, in their stored order (`orderBy('sort_order')->findWhere`).
pub async fn of_theme(channel_id: u32, theme_code: &str) -> laravel::Result<Vec<Section>> {
    Section::query()
        .filter(Section::channel_id.eq(channel_id))
        .filter(Section::theme_code.eq(theme_code))
        .order_by(Section::sort_order)
        .order_by(Section::id)
        .get()
        .await
}

/// `$this->findWhere(['type' => $type, 'theme_code' => $themeCode, 'channel_id' => $channelId])`.
pub async fn of_type(r#type: &str, theme_code: Option<&str>, channel_id: u32) -> laravel::Result<Vec<Section>> {
    let query = Section::query()
        .filter(Section::r#type.eq(r#type))
        .filter(Section::channel_id.eq(channel_id));

    let query = match theme_code {
        Some(theme_code) => query.filter(Section::theme_code.eq(theme_code)),
        None => query.filter(Section::theme_code.is_null()),
    };

    query.order_by(Section::id).get().await
}

/// `SectionRepository::closeOrderGaps`: the sections numbered from one in their stored order.
async fn close_order_gaps(sections: &mut [Section]) -> laravel::Result<()> {
    let mut ordered: Vec<&mut Section> = sections.iter_mut().collect();

    ordered.sort_by_key(|section| section.sort_order);

    for (index, section) in ordered.into_iter().enumerate() {
        let position = index as i32 + 1;

        if section.sort_order == position {
            continue;
        }

        update!(section { sort_order: position }).await?;
    }

    Ok(())
}

/// `SectionRepository::live`: the sections of the criteria the storefront shows.
async fn live(channel_id: u32, theme_code: &str, r#type: Option<&str>) -> laravel::Result<Vec<Section>> {
    let query = Section::query()
        .filter(Section::channel_id.eq(channel_id))
        .filter(Section::theme_code.eq(theme_code))
        .filter(Section::status.eq(true));

    let query = match r#type {
        Some(r#type) => query.filter(Section::r#type.eq(r#type)),
        None => query,
    };

    query.order_by(Section::sort_order).order_by(Section::id).get().await
}

/// `SectionRepository::drafted`: the sections of the criteria as the editor holds them, each
/// resolved to its pending status, order and options, the ones that end up off left out.
async fn drafted(
    channel_id: u32,
    theme_code: &str,
    r#type: Option<&str>,
    locale: &str,
) -> laravel::Result<Vec<(Section, TranslatedOptions)>> {
    let mut sections = of_theme(channel_id, theme_code).await?;

    if let Some(r#type) = r#type {
        sections.retain(|section| section.r#type == r#type);
    }

    let mut drafted = Vec::with_capacity(sections.len());

    for (mut section, mut translation) in with_translations(sections, locale).await? {
        if translation.locale == locale
            && let Some(draft) = translation.draft_options.clone()
        {
            translation.options = Some(sanitize_options(
                Some(&section.r#type),
                draft,
                section.theme_code.as_deref(),
            ));
        }

        if let Some(status) = section.draft_status {
            section.status = status;
        }

        if let Some(sort_order) = section.draft_sort_order {
            section.sort_order = sort_order;
        }

        if section.status {
            drafted.push((section, translation));
        }
    }

    drafted.sort_by_key(|(section, _)| section.sort_order);

    Ok(drafted)
}

/// Each section with its translation in `locale`, else in the fallback locale, else an empty one.
async fn with_translations(sections: Vec<Section>, locale: &str) -> laravel::Result<Vec<(Section, TranslatedOptions)>> {
    let ids: Vec<u32> = sections.iter().map(|section| section.id).collect();

    let translations = SectionTranslation::query()
        .filter(SectionTranslation::section_id.is_in(ids))
        .order_by(SectionTranslation::id)
        .get()
        .await?;

    let fallback = translator::fallback_locale();

    Ok(sections
        .into_iter()
        .map(|section| {
            let in_locale = |code: &str| {
                translations
                    .iter()
                    .find(|translation| translation.section_id == section.id && translation.locale == code)
                    .map(|translation| TranslatedOptions {
                        locale: translation.locale.clone(),
                        options: translation.options.clone(),
                        draft_options: translation.draft_options.clone(),
                    })
            };

            let translation = in_locale(locale)
                .or_else(|| in_locale(&fallback))
                .unwrap_or_else(|| TranslatedOptions {
                    locale: locale.to_owned(),
                    options: None,
                    draft_options: None,
                });

            (section, translation)
        })
        .collect())
}

/// `SectionRepository::sanitizeOptions`: the options cleaned through the type the section's theme
/// handles it with.
pub fn sanitize_options(r#type: Option<&str>, options: Value, theme_code: Option<&str>) -> Value {
    match section_schema::type_(theme_code, r#type) {
        Some(r#type) => r#type.sanitize(options),
        None => options,
    }
}

/// `SectionRepository::purgeUnreferencedMedia`: deletes the uploads neither the published nor the
/// drafted options of any locale name, sparing those uploaded since `keep_uploaded_since`.
async fn purge_unreferenced_media(section: &Section, keep_uploaded_since: Option<Timestamp>) -> laravel::Result<()> {
    let directory = media_directory(section);

    if !storage::directory_exists(&directory).await? {
        return Ok(());
    }

    let referenced = translations(section.id)
        .await?
        .iter()
        .map(|translation| {
            serde_json::to_string(&json!([translation.options, translation.draft_options])).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");

    let files: Vec<String> = storage::files(&directory)?.try_collect().await?;

    for file in files {
        let name = file.rsplit('/').next().unwrap_or_default();

        if referenced.contains(name) || uploaded_since(&file, keep_uploaded_since).await? {
            continue;
        }

        storage::delete(&file).await?;
    }

    Ok(())
}

/// `SectionRepository::uploadedSince`: whether the file was written at or after the moment.
async fn uploaded_since(file: &str, moment: Option<Timestamp>) -> laravel::Result<bool> {
    let Some(moment) = moment else {
        return Ok(false);
    };

    let Some(modified) = storage::last_modified(file).await? else {
        return Ok(false);
    };

    let modified = modified
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default();

    Ok(modified >= moment.as_second())
}

/// `SectionRepository::mediaDirectory`: where a section's uploads are kept.
pub fn media_directory(section: &Section) -> String {
    format!(
        "themes/{}/sections/{}",
        section.theme_code.as_deref().unwrap_or_default(),
        section.id
    )
}

/// `SectionRepository::makeRoomBelow`: every later section of the channel's theme moved down a
/// place.
async fn make_room_below(section: &Section) -> laravel::Result<()> {
    let query = Section::query()
        .filter(Section::channel_id.eq(section.channel_id))
        .filter(Section::sort_order.gt(section.sort_order));

    let query = match section.theme_code.as_deref() {
        Some(theme_code) => query.filter(Section::theme_code.eq(theme_code)),
        None => query.filter(Section::theme_code.is_null()),
    };

    query.increment(Section::sort_order, 1).await?;

    Ok(())
}

/// PHP's string cast of an input value.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        Value::Bool(true) => "1".to_owned(),
        Value::Bool(false) => String::new(),
        other => other.to_string(),
    }
}

/// PHP's integer cast of an input value.
fn php_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => text.trim().parse::<f64>().ok().map(|number| number as i64),
        Value::Bool(flag) => Some(i64::from(*flag)),
        _ => None,
    }
}

/// PHP's boolean cast of an input value.
fn php_bool(value: &Value) -> bool {
    match value {
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Null => false,
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// The entries of a list or a keyed array.
fn php_values(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        Value::Object(map) => map.values().collect(),
        _ => Vec::new(),
    }
}

/// The key views find [`load_layout_sections`]' data under.
pub const LAYOUT_SECTIONS: &str = "layoutSections";

/// The section types the storefront's layout draws on every page rather than the home page.
const LAYOUT_TYPES: [SectionTypeEnum; 2] = [SectionTypeEnum::FooterLinks, SectionTypeEnum::ServicesContent];

/// Loads, for the views about to render, what the layout's `@inject('sectionRepository')` reads:
/// whether the page is the preview, and the current channel's footer and services sections
/// (`findAllOfType`), drafted while previewing. Views render synchronously, so the shop
/// middleware and the preview call this before rendering.
pub async fn load_layout_sections() -> laravel::Result<()> {
    let Some(core) = core::try_current() else {
        return Ok(());
    };

    let Some(channel) = core.current_channel().cloned() else {
        return Ok(());
    };

    let locale = translator::locale();
    let theme_code = channel.theme.clone().unwrap_or_default();

    let mut types = Map::new();

    for r#type in LAYOUT_TYPES {
        let sections = find_all_of_type(r#type.value(), channel.id, &theme_code, &locale).await?;

        let sections = sections
            .into_iter()
            .map(|(section, translation)| {
                let mut data = serde_json::to_value(&section)?;
                data["options"] = translation.options.unwrap_or(Value::Null);
                Ok(data)
            })
            .collect::<laravel::Result<Vec<_>>>()?;

        types.insert(r#type.value().to_owned(), Value::Array(sections));
    }

    core.set_view_data(
        LAYOUT_SECTIONS,
        json!({ "previewing": is_previewing(), "types": types }),
    );

    Ok(())
}
