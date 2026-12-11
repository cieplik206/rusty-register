//! Port of `Webkul\Admin\Http\Controllers\Settings\LocaleController`.

use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidatesRequest};
use serde_json::json;

use super::{datagrid, message, uploads};
use crate::admin::data_grids::settings::locales::LocalesDataGrid;
use crate::events::{LocaleCreated, LocaleCreating, LocaleUpdated, LocaleUpdating};
use crate::http::validation::ImageAllowSvg;
use crate::models::core::Locale;
use crate::support::core::repositories::locales;
use crate::support::core::rules::Code;
use crate::support::translator::trans;

#[laravel::input]
#[validate(anyone)]
pub struct StoreLocale {
    #[validate(required, max_length(255), unique("locales", "code"), Code)]
    code: String,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, one_of("ltr", "rtl"))]
    direction: String,
    #[validate(each(ImageAllowSvg, extensions("jpeg", "jpg", "png", "svg", "webp")).label("Locale Logo").invalid("The :attribute field must be an image."))]
    logo_path: Option<Vec<UploadedFile>>,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateLocale {
    id: u32,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, one_of("ltr", "rtl"))]
    direction: String,
    #[validate(each(ImageAllowSvg, extensions("jpeg", "jpg", "png", "svg", "webp")).label("Locale Logo").invalid("The :attribute field must be an image."))]
    logo_path: Option<Vec<UploadedFile>>,
}

/// `admin.settings.locales.index`: the page, or its grid for the page's requests.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(LocalesDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.locales.index", ()).into_response())
}

/// `admin.settings.locales.store`.
pub async fn store(form: laravel::Result<Valid<StoreLocale>>) -> laravel::Result<Json<serde_json::Value>> {
    let Valid(form) = with_logo_label(form)?;

    LocaleCreating.dispatch().await?;

    let locale = locales::create(
        json!({ "code": form.code, "name": form.name, "direction": form.direction }),
        uploads(form.logo_path).await?,
    )
    .await?;

    LocaleCreated { locale }.dispatch().await?;

    Ok(message("admin::app.settings.locales.index.create-success"))
}

/// The message `logo_path.*` declares for an item that is not a file. The framework renders a list
/// item that fails its type check with the default message, without the item's label, so the
/// message is put on those items here: `The Locale Logo field must be an image.`
fn with_logo_label<T: ValidatesRequest>(validated: laravel::Result<Valid<T>>) -> laravel::Result<Valid<T>> {
    let error = match validated {
        Ok(valid) => return Ok(valid),
        Err(error) => error,
    };

    let Some(invalid) = error.downcast_ref::<InvalidInput>() else {
        return Err(error);
    };

    let mut labelled = InvalidInput::new();

    for (field, messages) in invalid.errors() {
        let is_logo = field
            .strip_prefix("logo_path.")
            .is_some_and(|index| index.parse::<usize>().is_ok());

        for message in messages {
            if is_logo && *message == format!("The {field} field is invalid.") {
                labelled.add(field.as_str(), "The Locale Logo field must be an image.");
            } else {
                labelled.add(field.as_str(), message.as_str());
            }
        }
    }

    if !invalid.form().is_empty() {
        labelled = labelled.for_form(invalid.form());
    }

    Err(labelled.into())
}

/// `admin.settings.locales.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Json<serde_json::Value>> {
    let locale = Locale::find_or_fail(id).await?;

    Ok(Json(json!({ "data": locale.to_array() })))
}

/// `admin.settings.locales.update`.
pub async fn update(form: laravel::Result<Valid<UpdateLocale>>) -> laravel::Result<Json<serde_json::Value>> {
    let Valid(form) = with_logo_label(form)?;

    LocaleUpdating { id: form.id }.dispatch().await?;

    let locale = locales::update(
        json!({ "name": form.name, "direction": form.direction }),
        form.id,
        uploads(form.logo_path).await?,
    )
    .await?;

    LocaleUpdated { locale }.dispatch().await?;

    Ok(message("admin::app.settings.locales.index.update-success"))
}

/// `admin.settings.locales.delete`: the last locale is never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    Locale::find_or_fail(id).await?;

    if Locale::query().count().await? == 1 {
        let body = json!({ "message": trans("admin::app.settings.locales.index.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    match locales::delete(id).await {
        Ok(_) => Ok(message("admin::app.settings.locales.index.delete-success").into_response()),
        Err(_) => {
            let body = json!({ "message": trans("admin::app.settings.locales.index.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
