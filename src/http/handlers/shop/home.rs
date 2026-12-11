//! `Webkul\Shop\Http\Controllers\HomeController`: the home page, its appearance preview and the
//! contact page.

use crate::support::views::composed as view;
use laravel::mail;
use laravel::prelude::*;
use serde_json::Value;

use super::api::categories::visible_category_tree;
use super::input;
use crate::customer::captcha::Captcha;
use crate::http::middleware::preview::{CHANNEL_PARAMETER, IMAGE_THEME_PARAMETER, LOCALE_PARAMETER};
use crate::http::middleware::secure_headers::framable;
use crate::http::validation::validate_with_messages;
use crate::models::theme::SectionTranslation;
use crate::shop::mail::contact_us::ContactUs;
use crate::support::core::{self, Core, config};
use crate::support::theme;
use crate::support::translator::{self, trans};
use crate::support::views::product_image::{PLACEHOLDER_URLS, placeholder_urls};
use crate::support::views::section_object::section_data;
use crate::theme::{sections, theme_catalog};

/// `shop.home.index`: the channel's live sections and its visible category tree.
pub async fn index() -> laravel::Result<Response> {
    let core = core::load().await?;
    let channel = core.current_channel().ok_or_else(|| laravel::abort(404))?;

    let sections = sections::get_renderable(channel.id, channel.theme.as_deref().unwrap_or_default()).await?;
    let section_ids: Vec<u32> = sections.iter().map(|section| section.id).collect();
    let translations = SectionTranslation::query()
        .filter(SectionTranslation::section_id.is_in(section_ids))
        .order_by(SectionTranslation::id)
        .get()
        .await?;

    let categories = visible_category_tree(channel.root_category_id).await?;

    let mut sections = sections
        .iter()
        .map(|section| section_data(section, &translations))
        .collect::<laravel::Result<Vec<_>>>()?;

    let now = laravel::now().timestamp();
    let boundary = sections
        .iter_mut()
        .filter(|s| s["type"] == crate::models::theme::Section::IMAGE_CAROUSEL)
        .filter_map(|s| crate::theme::slide_schedule::visible_images(&mut s["options"], now))
        .min();
    let mut response = view(
        "shop.home.index",
        serde_json::json!({
            "blogCards":crate::blog::cards(&channel.code,&crate::support::translator::locale(),None).await?,
            "sections": sections,
            "categories": categories,
            PLACEHOLDER_URLS: placeholder_urls(&["small"]).await?,
        }),
    )
    .into_response();
    if let Some(at) = boundary {
        response
            .extensions_mut()
            .insert(crate::theme::slide_schedule::CacheUntil(at));
    }
    Ok(response)
}

/// `shop.appearance.preview`: the previewed channel's home page in the requested theme, rendered
/// from the sections' unpublished edits with every image cut as that theme cuts it, framable by
/// the admin's appearance editor.
pub async fn preview() -> laravel::Result<Response> {
    if !crate::support::acl::has_permission("appearance.sections") {
        return Err(laravel::abort(403));
    }

    let core = core::load().await?;
    let channel = core.current_channel().cloned().ok_or_else(|| laravel::abort(404))?;

    let theme_code = previewed_theme(&core, channel.theme.as_deref())?;

    sections::mark_previewing();

    crate::image_cache::pin_theme(Some(&theme_code));

    let mut previewed = channel.clone();
    previewed.theme = Some(theme_code.clone());
    core.set_current_channel_to(previewed);

    theme::set(&theme_code);

    sections::load_layout_sections().await?;

    let locale = translator::locale();

    let drafted = sections::get_drafted_for_preview(channel.id, &theme_code, &locale).await?;

    let sections = drafted
        .iter()
        .map(|(section, translation)| {
            let mut data = serde_json::to_value(section)?;
            data["options"] = translation.options.clone().unwrap_or(Value::Null);
            Ok(data)
        })
        .collect::<laravel::Result<Vec<_>>>()?;

    let categories = visible_category_tree(channel.root_category_id).await?;

    let preview_theme = theme_catalog::find(&theme_code)
        .await?
        .and_then(|theme| theme["name"].as_str().map(str::to_owned))
        .unwrap_or_else(|| theme_code.clone());

    let response = view(
        "shop.home.index",
        serde_json::json!({
            "sections": sections,
            "categories": categories,
            "preview": true,
            "previewTheme": preview_theme,
            PLACEHOLDER_URLS: placeholder_urls(&["small"]).await?,
            "catalogQuery": {
                (IMAGE_THEME_PARAMETER): theme_code,
                (CHANNEL_PARAMETER): channel.code,
                (LOCALE_PARAMETER): locale,
            },
        }),
    )
    .into_response();

    Ok(framable(response))
}

/// `HomeController::previewedTheme`: the requested theme, which has to be installed when one is
/// named, else the channel's when it is installed, else `config('themes.shop-default')`.
fn previewed_theme(core: &Core, channel_theme: Option<&str>) -> laravel::Result<String> {
    match core.request().query.get("theme") {
        None | Some(Value::Null) => {}
        Some(Value::String(requested)) if requested.trim().is_empty() => {}
        Some(Value::String(requested)) => {
            if !theme_catalog::is_installed(requested) {
                return Err(laravel::abort(404));
            }

            return Ok(requested.clone());
        }
        Some(_) => return Err(laravel::abort(404)),
    }

    if let Some(channel_theme) = channel_theme.filter(|theme| !theme.is_empty())
        && theme_catalog::is_installed(channel_theme)
    {
        return Ok(channel_theme.to_owned());
    }

    Ok(config::get("themes.shop-default")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned())
}
/// `shop.home.contact_us`.
pub async fn contact_us() -> laravel::Result<Response> {
    Ok(view("shop.home.contact-us", ()).into_response())
}

/// `ContactRequest::rules`, with the captcha's while it is on.
async fn validate_contact(input: &Value) -> laravel::Result<()> {
    let captcha = Captcha::new();
    let rules = captcha.validations(
        [
            ("name".to_owned(), "string|required".to_owned()),
            ("email".to_owned(), "string|required".to_owned()),
            ("contact".to_owned(), "phone_number".to_owned()),
            ("message".to_owned(), "required".to_owned()),
        ]
        .into(),
    );
    let messages = captcha.validation_messages(Default::default());

    let rules: Vec<(&str, &str)> = rules
        .iter()
        .map(|(attribute, rule)| (attribute.as_str(), rule.as_str()))
        .collect();
    let messages: Vec<(&str, String)> = messages
        .iter()
        .map(|(key, message)| (key.as_str(), message.clone()))
        .collect();

    validate_with_messages(input, &rules, &messages).await
}

/// `shop.home.contact_us.send_mail`: the shopper's message queued to the admin.
pub async fn send_contact_us_mail(session: Session) -> laravel::Result<Response> {
    let input = input();

    validate_contact(&input).await?;

    let mut contact_us = serde_json::Map::new();
    for key in ["name", "email", "contact", "message"] {
        if let Some(value) = input.get(key) {
            contact_us.insert(key.to_owned(), value.clone());
        }
    }

    match mail::queue(ContactUs {
        contact_us: Value::Object(contact_us),
    })
    .await
    {
        Ok(_) => session.flash("success", trans("shop::app.home.thanks-for-contact", &[])),
        Err(error) => {
            session.flash("error", error.to_string());

            laravel::report(error);
        }
    }

    Ok(Redirect::back().into_response())
}
