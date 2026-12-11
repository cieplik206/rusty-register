//! Port of `Webkul\Admin\Http\Controllers\User\AccountController`: the signed-in admin's own
//! account.

use std::collections::BTreeMap;

use laravel::db::{self, Values, col};
use laravel::hash;
use laravel::http::UploadedFile;
use laravel::inertia::Page;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::{Value, json};

use crate::events::AdminPasswordUpdated;
use crate::http::auth::admin as auth;
use crate::http::validation::Mimes;
use crate::models::user::Admin;
use crate::support::core::media_file_name;
use crate::support::{core, translator};

/// `admin.account.edit`.
pub async fn edit(session: Session) -> laravel::Result<Page> {
    let user = auth::user(&session).await?.or_abort(401)?;

    let image_url = user.image.as_deref().map(crate::support::storage::url);

    let uploaded_images = match &user.image {
        Some(image) => json!([{
            "id": "image",
            "url": image_url,
            "file_name": media_file_name::file_name(image),
        }]),
        None => json!([]),
    };

    let mut user_json = serde_json::to_value(&user)?;
    user_json["image_url"] = json!(image_url);

    Ok(crate::admin_ui::page(
        "admin.account.edit",
        json!({ "user": user_json, "userUploadedImages": uploaded_images }),
    ))
}

/// `image_meta.*`: the name the media drawer asks the avatar to be stored under.
#[laravel::input]
pub struct ImageMeta {
    #[validate(max_length(150))]
    file_name: Option<String>,
}

#[laravel::input]
pub struct UpdateAccount {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(255), email)]
    email: Option<String>,
    #[validate(min_length(6), confirmed)]
    password: Option<String>,
    password_confirmation: Option<String>,
    #[validate(required, min_length(6))]
    current_password: String,
    #[validate(each)]
    image_meta: Option<BTreeMap<String, ImageMeta>>,
}

impl ValidatesRequest for UpdateAccount {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = core::current().admin().map(|admin| admin.id).unwrap_or_default();

        Ok(rules
            .field("email", [Rule::unique(Admin::email).ignore(id)])
            .each_value("image", [Rule::custom(Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]))])
            .keyed("image")
            .nullable_items("image")
            .item_label(
                "image",
                translator::trans("admin::app.components.media.images.image", &[]),
            ))
    }
}

/// `image[]` as a list of uploads.
#[laravel::input]
#[validate(anyone)]
struct ImageList {
    image: Option<Vec<Option<UploadedFile>>>,
}

/// `image[image_0]` as uploads keyed by the media drawer's image ids.
#[laravel::input]
#[validate(anyone)]
struct ImageMap {
    image: Option<BTreeMap<String, Option<UploadedFile>>>,
}

/// `current(request()->file('image'))`, sent as a list or keyed by image id.
async fn uploaded_image(request: &mut Request) -> laravel::Result<Option<UploadedFile>> {
    request.transform_input(|input| match input.get_mut("image") {
        Some(Value::Object(entries)) => entries.clear(),
        Some(Value::Array(entries)) => entries.clear(),
        Some(_) => {
            input.remove("image");
        }
        None => {}
    });

    let files: Vec<UploadedFile> = match request.validate::<ImageMap>().await {
        Ok(ImageMap { image }) => image.unwrap_or_default().into_values().flatten().collect(),
        Err(_) => request
            .validate::<ImageList>()
            .await?
            .image
            .unwrap_or_default()
            .into_iter()
            .flatten()
            .collect(),
    };

    Ok(files.into_iter().next())
}

/// `admin.account.update`: the account's details once the admin confirms their current password,
/// with the avatar uploaded, renamed or removed.
pub async fn update(session: Session, mut request: Request) -> laravel::Result<Redirect> {
    let user = auth::user(&session).await?.or_abort(401)?;
    let form = request.validate::<UpdateAccount>().await?;

    let has_image_input = core::current()
        .request()
        .input
        .get("image")
        .is_some_and(|image| !image.is_null());

    let image = uploaded_image(&mut request).await?;

    let confirmed = match user.password.as_ref() {
        Some(stored) => hash::check(&form.current_password, stored).await,
        None => false,
    };

    if !confirmed {
        session.flash(
            "warning",
            translator::trans("admin::app.account.edit.invalid-password", &[]),
        );

        return Ok(Redirect::back());
    }

    let mut values = Values::new().set("name", form.name.as_str());

    if let Some(email) = &form.email {
        values = values.set("email", email.as_str());
    }

    let new_password = form.password.as_deref().filter(|password| !password.is_empty());

    if let Some(password) = new_password {
        values = values.set("password", hash::make(password).await?.into_string());
    }

    let requested_file_name = form
        .image_meta
        .as_ref()
        .and_then(|meta| meta.values().next())
        .and_then(|meta| meta.file_name.clone());

    let image_path = if let Some(file) = image {
        if let Some(current) = &user.image {
            storage::delete(current).await?;
        }

        let contents = file.bytes().await?;
        let path = media_file_name::resolve(
            &format!("admins/{}", user.id),
            requested_file_name.as_deref(),
            &media_file_name::extension(file.client_name(), &contents),
        )
        .await?;

        storage::put(&path, contents).await?;

        Some(path)
    } else if !has_image_input {
        if let Some(current) = &user.image {
            storage::delete(current).await?;
        }

        None
    } else {
        match &user.image {
            Some(current) => Some(media_file_name::rename(current, requested_file_name.as_deref()).await?),
            None => None,
        }
    };

    db::table("admins")
        .filter(col("id").eq(user.id))
        .update(values.set("image", image_path).set("updated_at", laravel::now()))
        .await?;

    if new_password.is_some() {
        AdminPasswordUpdated {
            admin: Admin::find_or_fail(user.id).await?,
        }
        .dispatch()
        .await?;
    }

    session.flash(
        "success",
        translator::trans("admin::app.account.edit.update-success", &[]),
    );

    Ok(Redirect::back())
}
