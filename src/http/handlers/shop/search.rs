//! `Webkul\Shop\Http\Controllers\SearchController`: the search results page and the image search
//! upload.

use crate::support::views::composed as view;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, Rule, Rules, ValidatesRequest};
use serde_json::{Map, Value, json};

use super::input;
use crate::http::validation::{ImageAllowSvg, Mimes, validate};
use crate::magic_ai::MagicAi;
use crate::models::marketing::SearchTerm;
use crate::product::search::{SEARCH_IMAGES_DIRECTORY, storefront_suggestions};
use crate::support::core::sanitizer::{Sanitizer, mime_type};
use crate::support::core::{self, config::is_truthy};
use crate::support::php;
use crate::support::translator::{self, trans};
use crate::support::views::toolbar_object::toolbar_data;

/// `shop.search.index`.
pub async fn index() -> laravel::Result<Response> {
    validate(
        &input(),
        &[("query", r"sometimes|bail|required|string|regex:/^[^\\]+$/u")],
    )
    .await?;

    let core = core::load().await?;
    let query_string = core.request().query.clone();

    let query = query_string.get("query").cloned().unwrap_or(Value::Null);

    if let Value::String(term) = &query {
        let channel_id = core.current_channel().map(|channel| channel.id).unwrap_or_default();

        let search_term = SearchTerm::query()
            .filter(SearchTerm::term.eq(term.as_str()))
            .filter(SearchTerm::channel_id.eq(channel_id))
            .filter(SearchTerm::locale.eq(translator::locale()))
            .first()
            .await?;

        if let Some(redirect_url) = search_term
            .and_then(|search_term| search_term.redirect_url)
            .filter(|url| !url.is_empty())
        {
            return Ok(Redirect::to(redirect_url).into_response());
        }
    }

    let suggestion = if !input().as_object().is_some_and(|input| input.contains_key("suggest"))
        || query_string.get("suggest") != Some(&json!("0"))
    {
        storefront_suggestions(query.as_str()).await?
    } else {
        None
    };

    let mut params = Map::new();
    for key in ["sort", "limit", "mode"] {
        params.insert(key.to_owned(), query_string.get(key).cloned().unwrap_or(Value::Null));
    }

    let toolbar = toolbar_data(&params).await?;

    Ok(view(
        "shop.search.index",
        json!({
            "query": query,
            "suggestion": suggestion,
            "params": params,
            "toolbarData": toolbar,
        }),
    )
    .into_response())
}

/// The image search upload `upload` validates.
#[laravel::input]
pub struct SearchImageForm {
    image: Option<UploadedFile>,
}

impl ValidatesRequest for SearchImageForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    /// `required|image:allow_svg|mimes:jpeg,png,jpg,gif,svg,webp|max:2048`.
    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field(
            "image",
            vec![
                Rule::required(),
                Rule::custom(ImageAllowSvg),
                Rule::custom(Mimes(&["jpeg", "png", "jpg", "gif", "svg", "webp"])),
                Rule::max_kilobytes(2048),
            ],
        ))
    }
}

/// `shop.search.upload`: the image kept in the folder of the day, and the keywords Magic AI reads
/// from a raster image while image search through it is on.
pub async fn upload(request: Request) -> laravel::Result<Response> {
    let form: SearchImageForm = request.validate().await?;
    let image = form.image.ok_or_else(|| laravel::abort(422))?;

    let contents = image.bytes().await?;
    let detected_type = mime_type(&contents);

    let today = php::date("Y-m-d", &php::now());
    let path = image.store(format!("{SEARCH_IMAGES_DIRECTORY}/{today}")).await?;

    if !Sanitizer::new().sanitize_svg(&path, &detected_type).await? {
        let mut errors = InvalidInput::new();
        errors.add("image", trans("core::app.errors.invalid-svg", &[]));

        return Err(errors.into());
    }

    let image_url = laravel::storage::url(&path).await?;

    let core = core::load().await?;
    let mut use_ai = is_truthy(&core.config_data("magic_ai.general.settings.enabled"))
        && is_truthy(&core.config_data("magic_ai.storefront_features.image_search.enabled"))
        && detected_type != "image/svg+xml";

    let mut keywords = String::new();

    if use_ai {
        let image_path = image.path().to_string_lossy().into_owned();

        match laravel::resolve::<MagicAi>().await?.analyze_image(&image_path).await {
            Ok(found) => keywords = found,
            Err(error) => {
                laravel::report(error);

                use_ai = false;
            }
        }
    }

    Ok(Json(json!({
        "image_url": image_url,
        "keywords": keywords,
        "engine": if use_ai { "ai" } else { "tensorflow" },
    }))
    .into_response())
}
