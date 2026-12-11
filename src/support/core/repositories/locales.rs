//! Port of `Webkul\Core\Repositories\LocaleRepository`.

use std::path::Path;

use laravel::db::{self, Values, col};
use laravel::storage;
use laravel::validation::InvalidInput;
use serde_json::Value;

use super::{RepositoryEntityCreated, RepositoryEntityDeleted, RepositoryEntityUpdated, Upload, fill};
use crate::events::{LocaleDeleted, LocaleDeleting};
use crate::models::core::Locale;
use crate::support::core::media_file_name;
use crate::support::core::sanitizer::{Sanitizer, mime_type};
use crate::support::translator::trans;

/// The PHP class the repository's events and cache are named by.
pub const REPOSITORY: &str = "Webkul\\Core\\Repositories\\LocaleRepository";

/// `Locale::$fillable`.
const FILLABLE: [&str; 3] = ["code", "name", "direction"];

/// `LocaleRepository::all()`, cached until a write invalidates it.
pub async fn all() -> laravel::Result<Vec<Locale>> {
    super::remember(REPOSITORY, "all", "[\"*\"]", || Locale::query().get()).await
}

/// `LocaleRepository::create($data)`: the locale and its uploaded `logo_path` image, invalidating
/// the cache once the image is written.
pub async fn create(data: Value, logo: Vec<Upload>) -> laravel::Result<Locale> {
    let locale = db::transaction(async |_| {
        let id = db::table("locales")
            .insert_get_id(
                fill::fillable_row("locales", &data, &FILLABLE)
                    .await?
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now()),
                "id",
            )
            .await?;
        let id = u32::try_from(id).unwrap_or_default();

        RepositoryEntityCreated {
            repository: REPOSITORY,
            id: u64::from(id),
        }
        .dispatch()
        .await?;

        let mut locale = Locale::find_or_fail(id).await?;

        upload_image(&data, &logo, &mut locale).await?;

        Ok(locale)
    })
    .await?;

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id: u64::from(locale.id),
    }
    .dispatch()
    .await?;

    Ok(locale)
}

/// `LocaleRepository::update($data, $id)`: an image the form no longer carries is removed.
pub async fn update(data: Value, id: u32, logo: Vec<Upload>) -> laravel::Result<Locale> {
    let locale = db::transaction(async |_| {
        Locale::find_or_fail(id).await?;

        db::table("locales")
            .filter(col("id").eq(id))
            .update(
                fill::fillable_row("locales", &data, &FILLABLE)
                    .await?
                    .set("updated_at", laravel::now()),
            )
            .await?;

        RepositoryEntityUpdated {
            repository: REPOSITORY,
            id: u64::from(id),
        }
        .dispatch()
        .await?;

        let mut locale = Locale::find_or_fail(id).await?;

        upload_image(&data, &logo, &mut locale).await?;

        Ok(locale)
    })
    .await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id: u64::from(id),
    }
    .dispatch()
    .await?;

    Ok(locale)
}

/// `LocaleRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<bool> {
    LocaleDeleting { id }.dispatch().await?;

    let locale = Locale::find_or_fail(id).await?;

    let logo_path = locale.logo_path.clone().unwrap_or_default();

    locale.delete().await?;

    RepositoryEntityDeleted {
        repository: REPOSITORY,
        id: u64::from(id),
    }
    .dispatch()
    .await?;

    if !logo_path.is_empty() {
        storage::delete(&logo_path).await?;
    }

    LocaleDeleted { id }.dispatch().await?;

    Ok(true)
}

/// `uploadImage($localeImages, $locale)`: a locale whose form carries no `logo_path` loses its
/// logo; each uploaded image is sanitized when it is an SVG and stored as `locales/{code}.{ext}`.
///
/// As in PHP, a logo the form drops is unset but its file is left on the disk: the deletion is
/// guarded by `! empty()` of the very value the branch has just found missing.
async fn upload_image(data: &Value, uploads: &[Upload], locale: &mut Locale) -> laravel::Result<()> {
    let carries_logo = !uploads.is_empty() || data.get("logo_path").is_some_and(|logo| !logo.is_null());

    if !carries_logo {
        save_logo_path(locale, None).await?;

        return Ok(());
    }

    for image in uploads {
        let mime_type = mime_type(&image.contents);

        let path = format!(
            "locales/{}.{}",
            laravel::str::random(40),
            media_file_name::extension(&image.client_name, &image.contents)
        );

        storage::put(&path, image.contents.clone()).await?;

        if !Sanitizer::new().sanitize_svg(&path, &mime_type).await? {
            let mut errors = InvalidInput::new();
            errors.add("logo_path", trans("core::app.errors.invalid-svg", &[]));

            return Err(errors.into());
        }

        let client_extension = Path::new(&image.client_name)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();

        let logo_path = format!("locales/{}.{client_extension}", locale.code);

        storage::move_to(&path, &logo_path).await?;

        save_logo_path(locale, Some(logo_path)).await?;
    }

    Ok(())
}

/// `$locale->logo_path = $path; $locale->save()`.
async fn save_logo_path(locale: &mut Locale, logo_path: Option<String>) -> laravel::Result<()> {
    db::table("locales")
        .filter(col("id").eq(locale.id))
        .update(
            Values::new()
                .set("logo_path", logo_path.clone())
                .set("updated_at", laravel::now()),
        )
        .await?;

    locale.logo_path = logo_path;

    Ok(())
}
