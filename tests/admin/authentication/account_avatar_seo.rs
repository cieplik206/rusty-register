//! Port of `packages/Webkul/Admin/tests/Feature/Authentication/AccountAvatarSeoTest.php`.

use app::models::user::Admin;
use laravel::hash;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{ScreenAssertions, admin_session, form_fields, login_as_admin, route};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `makeAdminWithAvatar()`: an admin with a known password and, unless told otherwise, an avatar
/// stored on the disk.
async fn make_admin_with_avatar(with_image: bool) -> laravel::Result<Admin> {
    let mut admin = create!(Admin::factory() {
        password: Some(hash::make("admin123").await?),
    })
    .await?;

    if with_image {
        let image = format!("admins/{}/ow92mdlq.png", admin.id);

        update!(admin {
            image: Some(image.clone())
        })
        .await?;

        storage::put(&image, "avatar-contents").await?;
    }

    Ok(admin)
}

/// `accountUpdatePayload()`: the payload that updates the account of an admin, with the given
/// fields overriding the defaults.
fn account_update_payload(admin: &Admin, extra: Value) -> Value {
    let mut payload = json!({
        "name": admin.name,
        "email": admin.email,
        "current_password": "admin123",
        "password": null,
        "password_confirmation": null,
    });

    if let (Value::Object(payload), Value::Object(extra)) = (&mut payload, extra) {
        payload.extend(extra);
    }

    payload
}

// Avatar

#[laravel::test]
async fn should_name_the_avatar_by_its_label_when_it_is_not_an_image(app: Application) -> laravel::Result<()> {
    let admin = make_admin_with_avatar(false).await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route("admin.account.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        // `UploadedFile::fake()->image('avatar.php')`: a 10x10 PNG named `avatar.php`.
        .attach(
            "image[image_0]",
            Attachment::fake_image("avatar.png", 10, 10).named("avatar.php"),
        )
        .form(form_fields(account_update_payload(&admin, json!({}))))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image.image_0", "The Image field")]);
    Ok(())
}

#[laravel::test]
async fn should_render_the_seo_drawer_on_the_account_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.account.edit"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("image_meta");
    Ok(())
}

#[laravel::test]
async fn should_show_the_stored_avatar_in_the_header_of_the_account_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let admin = make_admin_with_avatar(true).await?;

    app.get(route("admin.account.edit"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows(&format!("admins/{}/ow92mdlq.png", admin.id));
    Ok(())
}

#[laravel::test]
async fn should_rename_the_admin_avatar_while_keeping_its_extension(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = make_admin_with_avatar(true).await?;

    app.put(route("admin.account.update"))
        .with_session(admin_session(&admin))
        .json(account_update_payload(
            &admin,
            json!({
                "image": { "image": "" },
                "image_meta": { "image": { "file_name": "Jane Doe Avatar" } },
            }),
        ))
        .await
        .assert_redirect();

    let expected = format!("admins/{}/jane-doe-avatar.png", admin.id);

    assert_eq!(Admin::find_or_fail(admin.id).await?.image, Some(expected.clone()));

    disk.assert_exists(&expected).await;
    Ok(())
}

#[laravel::test]
async fn should_name_a_newly_uploaded_avatar_after_the_requested_file_name(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = make_admin_with_avatar(false).await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route("admin.account.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("image[image_0]", Attachment::fake_image("DSC_0005.png", 20, 20))
        .form(form_fields(account_update_payload(
            &admin,
            json!({ "image_meta": { "image_0": { "file_name": "Jane Doe Avatar" } } }),
        )))
        .await
        .assert_redirect();

    assert_eq!(
        Admin::find_or_fail(admin.id).await?.image,
        Some(format!("admins/{}/jane-doe-avatar.png", admin.id))
    );

    let image = Admin::find_or_fail(admin.id).await?.image.unwrap_or_default();

    disk.assert_exists(&image).await;
    Ok(())
}

#[laravel::test]
async fn should_delete_the_avatar_file_when_the_image_is_removed(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = make_admin_with_avatar(true).await?;

    let original_path = admin.image.clone().unwrap_or_default();

    app.put(route("admin.account.update"))
        .with_session(admin_session(&admin))
        .json(account_update_payload(&admin, json!({})))
        .await
        .assert_redirect();

    assert_eq!(Admin::find_or_fail(admin.id).await?.image, None);

    disk.assert_missing(&original_path).await;
    Ok(())
}
