//! Port of `Webkul\Admin\Http\Controllers\Appearance\SectionController`: the section editor of a
//! theme on a channel that runs it, and the sections' drafts, media, order and publishing.

use std::collections::BTreeMap;

use laravel::http::UploadedFile;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Halt, input, input_bool, input_str, json_message, settle};
use crate::events::{
    SectionCreated, SectionCreating, SectionDeleted, SectionDeleting, SectionDraftDiscarded, SectionDraftDiscarding,
    SectionDraftSaved, SectionDraftSaving, SectionMediaUploaded, SectionMediaUploading, SectionReordered,
    SectionReordering, SectionUpdated, SectionUpdating,
};
use crate::http::middleware::preview::{CHANNEL_PARAMETER, LOCALE_PARAMETER};
use crate::http::validation::{Mimes, validate};
use crate::models::core::{Channel, Locale};
use crate::models::theme::Section;
use crate::support::core::{self, Core};
use crate::support::routes::{self, Param};
use crate::support::{theme_storage, translator};
use crate::theme::section_schema;
use crate::theme::sections::{self, OptionImages};
use crate::theme::theme_catalog;

/// `admin.appearance.sections.index`: the section editor of a theme, on the requested channel
/// when it runs the theme, else on the first that does; a theme no channel runs is sent back to
/// the gallery.
pub async fn index(session: Session, Params(code): Params<String>) -> laravel::Result<Response> {
    let theme = theme_or_fail(&code).await?;

    let core = core::load().await?;

    let Some(channel) = channel_running(&core, &code).await? else {
        session.flash(
            "warning",
            translator::trans("admin::app.appearance.sections.index.inactive-theme", &[]),
        );

        return Ok(routes::redirect("admin.appearance.themes.index")?.into_response());
    };

    let locale = requested_locale(&core, &channel);

    let channel_options = core
        .all_channels()
        .iter()
        .map(|option| {
            let theme = option
                .theme
                .clone()
                .filter(|theme| !theme.is_empty())
                .unwrap_or(code.clone());

            Ok(json!({
                "id": option.id,
                "name": core.channel_name(option),
                "url": routes::url(
                    "admin.appearance.sections.index",
                    vec![named("code", &theme), named("channel", &option.code)],
                )?,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    let mut locales: Vec<&Locale> = core.channel_locales(&channel);
    locales.sort_by(|a, b| a.name.cmp(&b.name));

    let locale_options = locales
        .iter()
        .map(|option| {
            Ok(json!({
                "code": option.code,
                "name": option.name,
                "url": routes::url(
                    "admin.appearance.sections.index",
                    vec![
                        named("code", &code),
                        named("channel", &channel.code),
                        named("locale", &option.code),
                    ],
                )?,
            }))
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    let section_types: Vec<Value> = section_schema::types(Some(&code))
        .iter()
        .map(|r#type| r#type.to_array())
        .collect();

    let mut scoped_channel = serde_json::to_value(&channel)?;
    scoped_channel["name"] = json!(core.channel_name(&channel));

    let data = json!({
        "scopedTheme": code,
        "scopedThemeName": theme["name"],
        "scopedChannel": scoped_channel,
        "scopedLocale": locale,
        "channelOptions": channel_options,
        "localeOptions": locale_options,
        "sections": editable_sections(&code, channel.id).await?,
        "sectionTypes": section_types,
        "previewUrl": routes::url(
            "shop.appearance.preview",
            vec![
                named("theme", &code),
                named(CHANNEL_PARAMETER, &channel.code),
                named(LOCALE_PARAMETER, locale["code"].as_str().unwrap_or_default()),
            ],
        )?,
        "publishUrl": routes::url(
            "admin.appearance.sections.publish",
            vec![named("code", &code), named("channel", &channel.code)],
        )?,
        "discardUrl": routes::url(
            "admin.appearance.sections.discard",
            vec![named("code", &code), named("channel", &channel.code)],
        )?,
        "urls": editor_urls().await?,
    });

    Ok(crate::admin_ui::page("admin.appearance.sections.index", data).into_response())
}

/// `admin.appearance.sections.store`: a section of the theme on the editor's channel, off and
/// held back from the storefront until it is published.
pub async fn store(Params(code): Params<String>) -> laravel::Result<Response> {
    settle(store_section(code).await)
}

async fn store_section(code: String) -> Result<Response, Halt> {
    theme_or_fail(&code).await?;

    let input = input();

    let types = format!("required|in:{}", type_codes(Some(&code)).join(","));

    validate(&input, &[("name", "required|max:255"), ("type", &types)]).await?;

    let core = core::load().await?;

    let channel = customizable_channel(&core, &code).await?;

    let name = php_string(&input["name"]);
    let r#type = php_string(&input["type"]);

    guard_singleton(&r#type, Some(&code), channel.id, None).await?;

    SectionCreating {}.dispatch().await?;

    let sort_order = editable_sections(&code, channel.id).await?.len() as i32 + 1;

    let section = create!(Section {
        name: name,
        r#type: r#type,
        channel_id: channel.id,
        theme_code: Some(code.clone()),
        sort_order: sort_order,
        status: false,
        draft_status: Some(true),
    })
    .await?;

    SectionCreated {
        section: section.clone(),
    }
    .dispatch()
    .await?;

    let ids: Vec<u32> = editable_sections(&code, channel.id)
        .await?
        .iter()
        .filter_map(|row| row["id"].as_u64().map(|id| id as u32))
        .collect();

    sections::reorder(&ids).await?;

    let section = sections::find_or_fail(section.id).await?;

    Ok(Json(json!({
        "section": section_row(&section).await?,
        "message": translator::trans("admin::app.appearance.sections.create-success", &[]),
    }))
    .into_response())
}

/// One slide of the legacy section form, as far as its upload goes.
#[derive(Deserialize, laravel::validation::Validate)]
struct SlideUpload {
    image: Option<UploadedFile>,
}

/// The options of one locale of the legacy section form, as far as their uploads go.
#[derive(Deserialize, laravel::validation::Validate)]
struct LocaleUploads {
    options: Option<Vec<Option<SlideUpload>>>,
}

/// The same options sent keyed rather than as a list.
#[derive(Deserialize, laravel::validation::Validate)]
struct KeyedLocaleUploads {
    options: Option<BTreeMap<String, Option<SlideUpload>>>,
}

/// `{$locale}[options][*][image]`: the legacy form's images, under the requested locale. A typed
/// input's fields are fixed, so the locales the form may post under are named one by one: those
/// Bagisto ships translations for.
#[laravel::input]
#[validate(anyone)]
struct LegacyUploads {
    #[serde(rename = "ar")]
    ar: Option<LocaleUploads>,
    #[serde(rename = "bn")]
    bn: Option<LocaleUploads>,
    #[serde(rename = "ca")]
    ca: Option<LocaleUploads>,
    #[serde(rename = "de")]
    de: Option<LocaleUploads>,
    #[serde(rename = "en")]
    en: Option<LocaleUploads>,
    #[serde(rename = "es")]
    es: Option<LocaleUploads>,
    #[serde(rename = "fa")]
    fa: Option<LocaleUploads>,
    #[serde(rename = "fr")]
    fr: Option<LocaleUploads>,
    #[serde(rename = "he")]
    he: Option<LocaleUploads>,
    #[serde(rename = "hi_IN")]
    hi_in: Option<LocaleUploads>,
    #[serde(rename = "id")]
    id: Option<LocaleUploads>,
    #[serde(rename = "it")]
    it: Option<LocaleUploads>,
    #[serde(rename = "ja")]
    ja: Option<LocaleUploads>,
    #[serde(rename = "nl")]
    nl: Option<LocaleUploads>,
    #[serde(rename = "pl")]
    pl: Option<LocaleUploads>,
    #[serde(rename = "pt_BR")]
    pt_br: Option<LocaleUploads>,
    #[serde(rename = "ro")]
    ro: Option<LocaleUploads>,
    #[serde(rename = "ru")]
    ru: Option<LocaleUploads>,
    #[serde(rename = "sin")]
    sin: Option<LocaleUploads>,
    #[serde(rename = "sw")]
    sw: Option<LocaleUploads>,
    #[serde(rename = "tr")]
    tr: Option<LocaleUploads>,
    #[serde(rename = "uk")]
    uk: Option<LocaleUploads>,
    #[serde(rename = "zh_CN")]
    zh_cn: Option<LocaleUploads>,
}

impl LegacyUploads {
    fn take(self, locale: &str) -> Option<LocaleUploads> {
        match locale {
            "ar" => self.ar,
            "bn" => self.bn,
            "ca" => self.ca,
            "de" => self.de,
            "en" => self.en,
            "es" => self.es,
            "fa" => self.fa,
            "fr" => self.fr,
            "he" => self.he,
            "hi_IN" => self.hi_in,
            "id" => self.id,
            "it" => self.it,
            "ja" => self.ja,
            "nl" => self.nl,
            "pl" => self.pl,
            "pt_BR" => self.pt_br,
            "ro" => self.ro,
            "ru" => self.ru,
            "sin" => self.sin,
            "sw" => self.sw,
            "tr" => self.tr,
            "uk" => self.uk,
            "zh_CN" => self.zh_cn,
            _ => None,
        }
    }
}

/// [`LegacyUploads`] with the options sent keyed rather than as a list.
#[laravel::input]
#[validate(anyone)]
struct KeyedLegacyUploads {
    #[serde(rename = "ar")]
    ar: Option<KeyedLocaleUploads>,
    #[serde(rename = "bn")]
    bn: Option<KeyedLocaleUploads>,
    #[serde(rename = "ca")]
    ca: Option<KeyedLocaleUploads>,
    #[serde(rename = "de")]
    de: Option<KeyedLocaleUploads>,
    #[serde(rename = "en")]
    en: Option<KeyedLocaleUploads>,
    #[serde(rename = "es")]
    es: Option<KeyedLocaleUploads>,
    #[serde(rename = "fa")]
    fa: Option<KeyedLocaleUploads>,
    #[serde(rename = "fr")]
    fr: Option<KeyedLocaleUploads>,
    #[serde(rename = "he")]
    he: Option<KeyedLocaleUploads>,
    #[serde(rename = "hi_IN")]
    hi_in: Option<KeyedLocaleUploads>,
    #[serde(rename = "id")]
    id: Option<KeyedLocaleUploads>,
    #[serde(rename = "it")]
    it: Option<KeyedLocaleUploads>,
    #[serde(rename = "ja")]
    ja: Option<KeyedLocaleUploads>,
    #[serde(rename = "nl")]
    nl: Option<KeyedLocaleUploads>,
    #[serde(rename = "pl")]
    pl: Option<KeyedLocaleUploads>,
    #[serde(rename = "pt_BR")]
    pt_br: Option<KeyedLocaleUploads>,
    #[serde(rename = "ro")]
    ro: Option<KeyedLocaleUploads>,
    #[serde(rename = "ru")]
    ru: Option<KeyedLocaleUploads>,
    #[serde(rename = "sin")]
    sin: Option<KeyedLocaleUploads>,
    #[serde(rename = "sw")]
    sw: Option<KeyedLocaleUploads>,
    #[serde(rename = "tr")]
    tr: Option<KeyedLocaleUploads>,
    #[serde(rename = "uk")]
    uk: Option<KeyedLocaleUploads>,
    #[serde(rename = "zh_CN")]
    zh_cn: Option<KeyedLocaleUploads>,
}

impl KeyedLegacyUploads {
    fn take(self, locale: &str) -> Option<KeyedLocaleUploads> {
        match locale {
            "ar" => self.ar,
            "bn" => self.bn,
            "ca" => self.ca,
            "de" => self.de,
            "en" => self.en,
            "es" => self.es,
            "fa" => self.fa,
            "fr" => self.fr,
            "he" => self.he,
            "hi_IN" => self.hi_in,
            "id" => self.id,
            "it" => self.it,
            "ja" => self.ja,
            "nl" => self.nl,
            "pl" => self.pl,
            "pt_BR" => self.pt_br,
            "ro" => self.ro,
            "ru" => self.ru,
            "sin" => self.sin,
            "sw" => self.sw,
            "tr" => self.tr,
            "uk" => self.uk,
            "zh_CN" => self.zh_cn,
            _ => None,
        }
    }
}

/// The images of the requested locale's options, keyed by the option they belong to. Every other
/// value is set aside first, so only the uploads are decoded, each at the place it was posted.
async fn option_images(mut request: Request, locale: String) -> laravel::Result<OptionImages> {
    let kept = locale.clone();

    request.transform_input(move |input| {
        input.retain(|key, _| *key == kept);

        if let Some(Value::Object(translated)) = input.get_mut(&kept) {
            translated.retain(|key, _| key == "options");

            match translated.get_mut("options") {
                Some(Value::Array(options)) => options.iter_mut().for_each(|option| *option = json!({})),
                Some(Value::Object(options)) => options.values_mut().for_each(|option| *option = json!({})),
                Some(_) => {
                    translated.remove("options");
                }
                None => {}
            }
        }
    });

    let mut images = OptionImages::new();

    match request.validate::<LegacyUploads>().await {
        Ok(uploads) => {
            let options = uploads
                .take(&locale)
                .and_then(|uploads| uploads.options)
                .unwrap_or_default();

            for (index, option) in options.into_iter().enumerate() {
                if let Some(image) = option.and_then(|option| option.image) {
                    images.insert(index.to_string(), image);
                }
            }
        }
        Err(_) => {
            let uploads = request.validate::<KeyedLegacyUploads>().await?;

            let options = uploads
                .take(&locale)
                .and_then(|uploads| uploads.options)
                .unwrap_or_default();

            for (key, option) in options {
                if let Some(image) = option.and_then(|option| option.image) {
                    images.insert(key, image);
                }
            }
        }
    }

    Ok(images)
}

/// `admin.appearance.sections.update`: the legacy section form, which saves straight to what the
/// storefront renders.
pub async fn update(session: Session, Params(id): Params<u32>, request: Request) -> laravel::Result<Response> {
    settle(update_section(session, id, request).await)
}

async fn update_section(session: Session, id: u32, request: Request) -> Result<Response, Halt> {
    let input = input();

    let theme_code = input.get("theme_code").map(php_string).filter(|code| !code.is_empty());

    let types = format!("required|in:{}", type_codes(theme_code.as_deref()).join(","));

    let core = core::load().await?;

    let channel_ids: Vec<String> = core
        .all_channels()
        .iter()
        .map(|channel| channel.id.to_string())
        .collect();
    let channels = format!("required|in:{}", channel_ids.join(","));

    validate(
        &input,
        &[
            ("name", "required|max:255"),
            ("sort_order", "required|numeric"),
            ("type", &types),
            ("channel_id", &channels),
            ("theme_code", "required"),
        ],
    )
    .await?;

    let section = section_or_fail(id).await?;

    let channel_id = php_int(&input["channel_id"]) as u32;
    let theme_code = theme_code.unwrap_or_default();
    let r#type = php_string(&input["type"]);

    if !theme_catalog::is_active(&theme_code, Some(channel_id)).await? {
        return Err(inactive_theme());
    }

    if section.r#type != r#type || section.channel_id != channel_id {
        guard_singleton(&r#type, Some(&theme_code), channel_id, Some(id)).await?;
    }

    let locale = input_str("locale");

    let mut data = Map::new();

    let mut only: Vec<String> = [
        "locale",
        "type",
        "name",
        "sort_order",
        "channel_id",
        "theme_code",
        "status",
    ]
    .iter()
    .map(|key| (*key).to_owned())
    .collect();

    if let Some(locale) = &locale {
        only.push(locale.clone());
    }

    for key in only {
        if let Some(value) = input.get(&key) {
            data.insert(key, value.clone());
        }
    }

    SectionUpdating { id }.dispatch().await?;

    data.insert("status".to_owned(), json!(input_str("status").as_deref() == Some("on")));

    let images = option_images(request, core.requested_locale_code()).await?;

    let input = match input {
        Value::Object(input) => input,
        _ => Map::new(),
    };

    let section = sections::update(data, id, &input, &images).await?;

    SectionUpdated {
        section: section.clone(),
    }
    .dispatch()
    .await?;

    session.flash(
        "success",
        translator::trans("admin::app.appearance.sections.update-success", &[]),
    );

    let url = routes::url(
        "admin.appearance.sections.index",
        vec![named("code", section.theme_code.as_deref().unwrap_or_default())],
    )?;

    Ok(Redirect::to(url).into_response())
}

/// `admin.appearance.sections.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    settle(destroy_section(id).await)
}

async fn destroy_section(id: u32) -> Result<Response, Halt> {
    section_or_fail(id).await?;

    SectionDeleting { id }.dispatch().await?;

    sections::delete(id).await?;

    SectionDeleted { id }.dispatch().await?;

    Ok(Json(json!({
        "message": translator::trans("admin::app.appearance.sections.delete-success", &[]),
    }))
    .into_response())
}

/// `admin.appearance.sections.fields`: the section's field schema, and the values the editor
/// shows: its draft when one is pending, else its published options.
pub async fn fields(Params(id): Params<u32>) -> laravel::Result<Response> {
    settle(section_fields(id).await)
}

async fn section_fields(id: u32) -> Result<Response, Halt> {
    let section = section_or_fail(id).await?;

    let locale = core::load().await?.requested_locale_code();

    let translation = sections::translate(section.id, &locale).await?;

    let r#type = section.type_instance();

    let options = translation
        .and_then(|translation| translation.draft_options.or(translation.options))
        .unwrap_or_else(|| json!([]));

    let schema = match &r#type {
        Some(r#type) => r#type.fields().await?,
        None => Vec::new(),
    };

    let options = match &r#type {
        Some(r#type) => r#type.prepare_for_editor(options),
        None => options,
    };

    let options = if php_truthy(&options) { options } else { json!({}) };

    Ok(Json(json!({ "schema": schema, "options": options })).into_response())
}

/// `admin.appearance.sections.draft`: the section's unpublished options, which the preview
/// renders.
pub async fn save_draft(Params(id): Params<u32>) -> laravel::Result<Response> {
    settle(save_section_draft(id).await)
}

async fn save_section_draft(id: u32) -> Result<Response, Halt> {
    let input = input();

    validate(&input, &[("options", "required|array")]).await?;

    section_or_fail(id).await?;

    SectionDraftSaving { id }.dispatch().await?;

    let locale = core::load().await?.requested_locale_code();

    let section = sections::save_draft(id, &locale, input["options"].clone()).await?;

    SectionDraftSaved {
        section: section.clone(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({ "has_draft": sections::has_draft(&section).await? })).into_response())
}

/// `request()->validate(['file' => 'required|mimes:bmp,jpeg,jpg,png,webp,mp4,webm,ogg|max:51200'])`.
#[laravel::input]
#[validate(anyone)]
pub struct MediaUpload {
    #[validate(required, Mimes(&["bmp", "jpeg", "jpg", "png", "webp", "mp4", "webm", "ogg"]), max_kilobytes(51200))]
    file: Option<UploadedFile>,
}

/// `admin.appearance.sections.media`: one uploaded file stored for the section, with the path to
/// record and the reference to write into markup.
pub async fn upload_media(Params(id): Params<u32>, Valid(form): Valid<MediaUpload>) -> laravel::Result<Response> {
    settle(store_media(id, form).await)
}

async fn store_media(id: u32, form: MediaUpload) -> Result<Response, Halt> {
    section_or_fail(id).await?;

    let Some(file) = form.file else {
        return Err(Halt::Fail(laravel::abort(422)));
    };

    SectionMediaUploading { id }.dispatch().await?;

    let media = sections::store_media(id, &file).await?;

    SectionMediaUploaded {
        id,
        path: media.path.clone(),
        r#type: media.r#type.to_owned(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({
        "path": media.path,
        "type": media.r#type,
        "ref": theme_storage::media_reference(Some(&media.path)),
    }))
    .into_response())
}

/// `admin.appearance.sections.publish`: every pending edit of the theme's channel published, as a
/// whole set as the order is relative across the sections.
pub async fn publish(Params(code): Params<String>) -> laravel::Result<Response> {
    settle(publish_sections(code).await)
}

async fn publish_sections(code: String) -> Result<Response, Halt> {
    theme_or_fail(&code).await?;

    let core = core::load().await?;

    let channel = customizable_channel(&core, &code).await?;

    let drafted = sections::drafted_sections(channel.id, &code).await?;

    for section in &drafted {
        SectionUpdating { id: section.id }.dispatch().await?;
    }

    let published = sections::publish_drafts(drafted).await?;

    for section in &published {
        SectionUpdated {
            section: section.clone(),
        }
        .dispatch()
        .await?;
    }

    Ok(Json(json!({
        "published": published.len(),
        "sections": editable_sections(&code, channel.id).await?,
        "message": translator::trans("admin::app.appearance.sections.update-success", &[]),
    }))
    .into_response())
}

/// `admin.appearance.sections.discard`: every pending edit of the theme's channel thrown away.
pub async fn discard(Params(code): Params<String>) -> laravel::Result<Response> {
    settle(discard_sections(code).await)
}

async fn discard_sections(code: String) -> Result<Response, Halt> {
    theme_or_fail(&code).await?;

    let core = core::load().await?;

    let channel = customizable_channel(&core, &code).await?;

    let drafted = sections::drafted_sections(channel.id, &code).await?;

    for section in &drafted {
        SectionDraftDiscarding { id: section.id }.dispatch().await?;
    }

    let discarded = sections::discard_drafts(drafted).await?;

    for section in &discarded {
        SectionDraftDiscarded {
            section: section.clone(),
        }
        .dispatch()
        .await?;
    }

    Ok(Json(json!({
        "discarded": discarded.len(),
        "sections": editable_sections(&code, channel.id).await?,
        "message": translator::trans("admin::app.appearance.sections.index.discarded", &[]),
    }))
    .into_response())
}

/// `admin.appearance.sections.status`: the section turned on or off, held until it is published.
pub async fn status(Params(id): Params<u32>) -> laravel::Result<Response> {
    settle(section_status(id).await)
}

async fn section_status(id: u32) -> Result<Response, Halt> {
    section_or_fail(id).await?;

    SectionDraftSaving { id }.dispatch().await?;

    let status = input_bool("status");

    let section = sections::save_status_draft(id, status).await?;

    SectionDraftSaved {
        section: section.clone(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({
        "status": status,
        "has_draft": sections::has_draft(&section).await?,
    }))
    .into_response())
}

/// `admin.appearance.sections.duplicate`: a copy of the section, directly below it.
pub async fn duplicate(Params(id): Params<u32>) -> laravel::Result<Response> {
    settle(duplicate_section(id).await)
}

async fn duplicate_section(id: u32) -> Result<Response, Halt> {
    let section = section_or_fail(id).await?;

    guard_singleton(&section.r#type, section.theme_code.as_deref(), section.channel_id, None).await?;

    SectionCreating {}.dispatch().await?;

    let section = sections::duplicate(id).await?;

    SectionCreated {
        section: section.clone(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({
        "section": section_row(&section).await?,
        "message": translator::trans("admin::app.appearance.sections.create-success", &[]),
    }))
    .into_response())
}

/// `admin.appearance.sections.reorder`: the new order of the dragged list, held until it is
/// published, the pinned sections kept last.
pub async fn reorder() -> laravel::Result<Response> {
    settle(reorder_sections().await)
}

async fn reorder_sections() -> Result<Response, Halt> {
    let input = input();

    validate(
        &input,
        &[("sections", "required|array|min:1"), ("sections.*", "required|integer")],
    )
    .await?;

    let requested: Vec<u32> = match &input["sections"] {
        Value::Array(ids) => ids.iter().collect::<Vec<_>>(),
        Value::Object(ids) => ids.values().collect::<Vec<_>>(),
        _ => Vec::new(),
    }
    .into_iter()
    .map(|id| php_int(id) as u32)
    .collect();

    let found = Section::query()
        .filter(Section::id.is_in(requested.clone()))
        .order_by(Section::id)
        .get()
        .await?;

    for section in &found {
        if !is_customizable(section).await? {
            return Err(inactive_theme());
        }
    }

    let pinned: Vec<u32> = found
        .iter()
        .filter(|section| is_pinned(section))
        .map(|section| section.id)
        .collect();

    let mut ids: Vec<u32> = requested.iter().copied().filter(|id| !pinned.contains(id)).collect();
    ids.extend(requested.iter().copied().filter(|id| pinned.contains(id)));

    SectionReordering { ids: ids.clone() }.dispatch().await?;

    sections::save_order_draft(&ids).await?;

    let reordered = Section::query()
        .filter(Section::id.is_in(ids.clone()))
        .order_by(Section::id)
        .get()
        .await?;

    SectionReordered {
        ids: reordered.iter().map(|section| section.id).collect(),
    }
    .dispatch()
    .await?;

    let mut pending = Map::new();

    for section in &reordered {
        pending.insert(section.id.to_string(), json!(sections::has_draft(section).await?));
    }

    Ok(Json(json!({ "pending": pending })).into_response())
}

/// `SectionController::editorUrls`: the endpoints the editor calls, `__ID__` standing in for the
/// section.
async fn editor_urls() -> laravel::Result<Value> {
    let url = |name: &str| routes::url(name, vec![named("id", "__ID__")]);

    Ok(json!({
        "duplicate": url("admin.appearance.sections.duplicate")?,
        "status": url("admin.appearance.sections.status")?,
        "fields": url("admin.appearance.sections.fields")?,
        "draft": url("admin.appearance.sections.draft")?,
        "media": url("admin.appearance.sections.media")?,
        "media_base": theme_storage::base().await?,
        "delete": url("admin.appearance.sections.delete")?,
    }))
}

/// `SectionController::requestedChannel`: the channel the request names, else the default one.
fn requested_channel(core: &Core) -> Option<Channel> {
    input_str("channel")
        .and_then(|code| core.channel_by_code(&code).cloned())
        .or_else(|| core.default_channel().cloned())
}

/// `SectionController::channelRunning`: the requested channel when it runs the theme, else the
/// one the panel is opened on, else the first that does.
async fn channel_running(core: &Core, code: &str) -> laravel::Result<Option<Channel>> {
    let channels = theme_catalog::active_channels(code).await?;

    let requested = input_str("channel");
    let current = core.current_channel_code().map(str::to_owned);

    Ok(requested
        .and_then(|requested| channels.iter().find(|channel| channel.code == requested).cloned())
        .or_else(|| current.and_then(|current| channels.iter().find(|channel| channel.code == current).cloned()))
        .or_else(|| channels.first().cloned()))
}

/// `SectionController::customizableChannel`: the requested channel, refused unless it runs the
/// theme.
async fn customizable_channel(core: &Core, code: &str) -> Result<Channel, Halt> {
    let Some(channel) = requested_channel(core) else {
        return Err(inactive_theme());
    };

    if !theme_catalog::is_active(code, Some(channel.id)).await? {
        return Err(inactive_theme());
    }

    Ok(channel)
}

/// `SectionController::requestedLocale`: the requested locale when the channel runs it, else the
/// application's, else the channel's first, else the current one.
fn requested_locale(core: &Core, channel: &Channel) -> Value {
    let locales = core.channel_locales(channel);

    let requested = input_str("locale");
    let app_locale = translator::locale();

    let locale = requested
        .and_then(|code| locales.iter().find(|locale| locale.code == code).copied())
        .or_else(|| locales.iter().find(|locale| locale.code == app_locale).copied())
        .or_else(|| locales.first().copied())
        .or_else(|| core.current_locale());

    locale
        .and_then(|locale| serde_json::to_value(locale).ok())
        .unwrap_or_else(|| json!({ "code": app_locale }))
}

/// `SectionController::sectionOrFail`: the section, a 404 once it is gone, a 403 when its theme is
/// not the one its channel runs.
async fn section_or_fail(id: u32) -> Result<Section, Halt> {
    let Some(section) = sections::find(id).await? else {
        return Err(Halt::Respond(json_message(
            404,
            "admin::app.appearance.sections.index.gone",
        )));
    };

    if !is_customizable(&section).await? {
        return Err(inactive_theme());
    }

    Ok(section)
}

/// `SectionController::isCustomizable`: whether the section belongs to the theme its channel runs.
async fn is_customizable(section: &Section) -> laravel::Result<bool> {
    theme_catalog::is_active(
        section.theme_code.as_deref().unwrap_or_default(),
        Some(section.channel_id),
    )
    .await
}

/// `SectionController::inactiveThemeResponse`.
fn inactive_theme() -> Halt {
    Halt::Respond(json_message(403, "admin::app.appearance.sections.index.inactive-theme"))
}

/// `SectionController::themeOrFail`: the catalog's entry of an installed theme, else a 404.
async fn theme_or_fail(code: &str) -> laravel::Result<Value> {
    if !theme_catalog::is_installed(code) {
        return Err(laravel::abort(404));
    }

    Ok(theme_catalog::find(code).await?.unwrap_or(Value::Null))
}

/// `SectionController::editableSections`: the theme's sections in render order with the pinned
/// ones last, shaped for the editor's list.
async fn editable_sections(theme_code: &str, channel_id: u32) -> laravel::Result<Vec<Value>> {
    let mut sections = sections::of_theme(channel_id, theme_code).await?;

    sections.sort_by_key(|section| u8::from(is_pinned(section)));

    let mut rows = Vec::with_capacity(sections.len());

    for section in &sections {
        rows.push(section_row(section).await?);
    }

    Ok(rows)
}

/// `SectionController::guardSingleton`: refuses a second section of a type a channel holds only one
/// of.
async fn guard_singleton(
    r#type: &str,
    theme_code: Option<&str>,
    channel_id: u32,
    ignore_id: Option<u32>,
) -> Result<(), Halt> {
    let Some(section_type) = section_schema::type_(theme_code, Some(r#type)) else {
        return Ok(());
    };

    if !section_type.is_singleton() {
        return Ok(());
    }

    let existing = sections::of_type(r#type, theme_code, channel_id)
        .await?
        .into_iter()
        .filter(|section| Some(section.id) != ignore_id)
        .count();

    if existing == 0 {
        return Ok(());
    }

    let mut errors = InvalidInput::new();

    errors.add(
        "type",
        translator::trans(
            "admin::app.appearance.sections.create.singleton-exists",
            &[("type", &section_type.title())],
        ),
    );

    Err(Halt::Fail(errors.into()))
}

/// `SectionController::isPinned`: whether the section is fixed to the bottom of the page.
fn is_pinned(section: &Section) -> bool {
    section.type_instance().is_some_and(|r#type| r#type.is_pinned())
}

/// `SectionController::sectionRow`: one section, shaped for the editor's list.
async fn section_row(section: &Section) -> laravel::Result<Value> {
    Ok(json!({
        "id": section.id,
        "name": section.name,
        "type": section.r#type,
        "status": section.draft_status.unwrap_or(section.status),
        "has_draft": sections::has_draft(section).await?,
        "is_pinned": is_pinned(section),
    }))
}

/// `$this->sectionSchema->types($code)->keys()`.
fn type_codes(theme_code: Option<&str>) -> Vec<String> {
    section_schema::types(theme_code)
        .into_iter()
        .map(|r#type| r#type.code)
        .collect()
}

fn named(key: &str, value: &str) -> Param {
    Param::Named(key.to_owned(), value.to_owned())
}

/// PHP's string cast of an input value.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// PHP's integer cast of an input value.
fn php_int(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64),
        Value::String(text) => text.trim().parse::<f64>().map(|number| number as i64).unwrap_or(0),
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}

/// PHP's truthiness of `?:`.
fn php_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}
