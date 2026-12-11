//! Port of `packages/Webkul/Admin/tests/Feature/Settings/LocaleTest.php`.

use app::events::{LocaleCreated, LocaleCreating, LocaleDeleted, LocaleDeleting, LocaleUpdated, LocaleUpdating};
use app::models::core::Locale;
use app::support::faker::lexify;
use app::support::translator::trans;
use laravel::event;
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with};

/// `beforeEach`: `Storage::fake()`, the default disk.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `uniqueLocaleCode()`: a locale code in the `xx_YY` form that no locale holds yet.
async fn unique_locale_code() -> laravel::Result<String> {
    loop {
        let code = fake(|f| format!("{}_{}", lexify(f, "??"), lexify(f, "??").to_uppercase()));

        if Locale::query().filter(Locale::code.eq(&code)).first().await?.is_none() {
            return Ok(code);
        }
    }
}

/// `UploadedFile::fake()->image($name)`: a 10x10 PNG under the given name.
fn fake_image(name: &str) -> Attachment {
    Attachment::fake_image("image.png", 10, 10).named(name)
}

/// `UploadedFile::fake()->createWithContent($name, $content)`.
fn file_with_content(name: &str, content: &str) -> Attachment {
    Attachment::from_data(content.as_bytes().to_vec(), name)
}

/// `Storage::get($path)`.
async fn contents(disk: &FakeDisk, path: &str) -> laravel::Result<String> {
    Ok(String::from_utf8_lossy(&disk.get(path).await?).into_owned())
}

/// `Storage::allFiles($directory)`.
async fn all_files(disk: &FakeDisk, directory: &str) -> laravel::Result<Vec<String>> {
    disk.all_files(directory).try_collect().await
}

/// `postJson`/`putJson` of the locale form with a logo upload: the file goes alongside the JSON
/// fields.
fn locale_form(fields: Value) -> Vec<(String, String)> {
    form_fields(fields)
}

// Index

#[laravel::test]
async fn should_return_the_locale_index_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.settings.locales.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.settings.locales.index.title", &[]));
    assert_see_text(&response, &trans("admin::app.settings.locales.index.create-btn", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_locale_index_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    app.get(route("admin.settings.locales.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_store_a_newly_created_locale(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;
    let name = fake(|f| f.name());
    let direction = fake(|f| f.pick(&["ltr", "rtl"]).to_string());

    let response = app
        .post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .form(locale_form(
            json!({ "code": code, "name": name, "direction": direction }),
        ))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.locales.index.create-success", &[]),
    );

    app.assert_database_has("locales", json!({ "code": code, "name": name, "direction": direction }))
        .await;

    disk.assert_exists(&format!("locales/{code}.png")).await;
    Ok(())
}

#[laravel::test]
async fn should_store_a_locale_with_an_svg_logo(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            "logo_path[0]",
            file_with_content(
                "logo.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#,
            ),
        )
        .form(locale_form(json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" })))
        .await
        .assert_ok();

    app.assert_database_has(
        "locales",
        json!({ "code": code, "logo_path": format!("locales/{code}.svg") }),
    )
    .await;

    disk.assert_exists(&format!("locales/{code}.svg")).await;
    Ok(())
}

#[laravel::test]
async fn should_strip_a_script_out_of_an_svg_logo(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            "logo_path[0]",
            file_with_content(
                "logo.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect/></svg>"#,
            ),
        )
        .form(locale_form(
            json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }),
        ))
        .await
        .assert_ok();

    let svg = contents(&disk, &format!("locales/{code}.svg")).await?;

    assert!(svg.contains("<rect"));
    assert!(!svg.contains("script"));
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_svg_logo_that_cannot_be_read_and_store_nothing(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", file_with_content("logo.svg", "<svg><rect></svg>"))
        .form(locale_form(
            json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }),
        ))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("logo_path", &trans("core::app.errors.invalid-svg", &[]))]);

    app.assert_database_missing("locales", json!({ "code": code })).await;

    assert!(all_files(&disk, "locales").await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_the_code_belongs_to_another_locale_on_store(
    app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "code": locale.code, "name": fake(|f| f.name()), "direction": "ltr" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "logo_path": ["INVALID_FORMAT_OF_LOGO_PATH"] }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_invalid(&["name"])
        .assert_invalid(&["direction"])
        .assert_invalid_messages(&[("logo_path.0", "The Locale Logo field")]);
    Ok(())
}

#[laravel::test]
async fn should_reject_a_tampered_file_upload_on_store(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("tampered.php"))
        .form(locale_form(
            json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }),
        ))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("logo_path.0", "The Locale Logo field")]);
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_locale_details_for_edit(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.settings.locales.edit", vec![locale.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_fragment(serde_json::to_value(&locale)?);
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_an_existing_locale(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());
    let direction = fake(|f| f.pick(&["ltr", "rtl"]).to_string());

    let response = app
        .put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .form(locale_form(json!({
            "id": locale.id,
            "code": locale.code,
            "name": name,
            "direction": direction,
        })))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.locales.index.update-success", &[]),
    );

    app.assert_database_has(
        "locales",
        json!({ "id": locale.id, "name": name, "direction": direction }),
    )
    .await;

    disk.assert_exists(&format!("locales/{}.png", locale.code)).await;
    Ok(())
}

#[laravel::test]
async fn should_replace_the_svg_logo_of_a_locale_that_already_holds_one(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let mut locale = Locale::factory().create().await?;

    let logo_path = format!("locales/{}.svg", locale.code);

    update!(locale {
        logo_path: Some(logo_path.clone())
    })
    .await?;

    disk.put(&logo_path, r#"<svg xmlns="http://www.w3.org/2000/svg"><circle/></svg>"#)
        .await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            "logo_path[0]",
            file_with_content(
                "logo.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#,
            ),
        )
        .form(locale_form(json!({
            "id": locale.id,
            "code": locale.code,
            "name": fake(|f| f.name()),
            "direction": "ltr",
        })))
        .await
        .assert_ok();

    let svg = contents(&disk, &logo_path).await?;

    assert!(svg.contains("<rect"));
    assert!(!svg.contains("<circle"));
    assert_eq!(all_files(&disk, "locales").await?, vec![logo_path]);
    Ok(())
}

#[laravel::test]
async fn should_keep_the_current_logo_when_its_svg_replacement_cannot_be_read(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let mut locale = Locale::factory().create().await?;

    let logo_path = format!("locales/{}.svg", locale.code);

    update!(locale {
        logo_path: Some(logo_path.clone())
    })
    .await?;

    let current =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

    disk.put(&logo_path, current).await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", file_with_content("logo.svg", "<svg><rect></svg>"))
        .form(locale_form(json!({
            "id": locale.id,
            "code": locale.code,
            "name": fake(|f| f.name()),
            "direction": "ltr",
        })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("logo_path", &trans("core::app.errors.invalid-svg", &[]))]);

    assert_eq!(contents(&disk, &logo_path).await?, current);
    assert_eq!(all_files(&disk, "locales").await?, vec![logo_path.clone()]);
    assert_eq!(Locale::find_or_fail(locale.id).await?.logo_path, Some(logo_path));
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_update(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .json(json!({ "id": locale.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"])
        .assert_invalid(&["direction"]);
    Ok(())
}

#[laravel::test]
async fn should_reject_a_tampered_file_upload_on_update(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    app.put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("tampered.php"))
        .form(locale_form(json!({
            "id": locale.id,
            "name": fake(|f| f.name()),
            "direction": "ltr",
        })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("logo_path.0", "The Locale Logo field")]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_locale(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = app
        .delete(route_with("admin.settings.locales.delete", vec![locale.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.settings.locales.index.delete-success", &[]),
    );

    app.assert_database_missing("locales", json!({ "id": locale.id })).await;
    Ok(())
}

// Events

#[laravel::test]
async fn should_announce_a_locale_creation_exactly_once_from_the_controller(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .json(json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }))
        .await
        .assert_ok();

    events.assert_dispatched_times::<LocaleCreating>(1);

    events.assert_dispatched_times::<LocaleCreated>(1);

    events.assert_dispatched_where::<LocaleCreated>(|event| event.locale.code == code);
    Ok(())
}

#[laravel::test]
async fn should_announce_a_locale_update_exactly_once_carrying_the_id_then_the_model(
    app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());

    app.put(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .json(json!({
            "id": locale.id,
            "code": locale.code,
            "name": name,
            "direction": "ltr",
        }))
        .await
        .assert_ok();

    events.assert_dispatched_times::<LocaleUpdating>(1);

    events.assert_dispatched_times::<LocaleUpdated>(1);

    events.assert_dispatched_where::<LocaleUpdating>(|event| event.id == locale.id);

    events.assert_dispatched_where::<LocaleUpdated>(|event| event.locale.name == name);
    Ok(())
}

#[laravel::test]
async fn should_carry_the_stored_logo_on_the_locale_creation_event(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .form(locale_form(
            json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }),
        ))
        .await
        .assert_ok();

    let expected = format!("locales/{code}.png");

    events
        .assert_dispatched_where::<LocaleCreated>(|event| event.locale.logo_path.as_deref() == Some(expected.as_str()));
    Ok(())
}

#[laravel::test]
async fn should_announce_a_locale_deletion_exactly_once_from_the_repository(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    Locale::factory().create().await?;

    let locale = Locale::factory().create().await?;

    let events = event::fake();

    let admin = login_as_admin().await?;

    app.delete(route_with("admin.settings.locales.delete", vec![locale.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    events.assert_dispatched_times::<LocaleDeleting>(1);

    events.assert_dispatched_times::<LocaleDeleted>(1);

    events.assert_dispatched_where::<LocaleDeleted>(|event| event.id == locale.id);
    Ok(())
}

#[laravel::test]
async fn should_remove_the_stored_logo_when_a_locale_is_deleted(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    let code = unique_locale_code().await?;

    app.post(route("admin.settings.locales.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[0]", fake_image("logo.png"))
        .form(locale_form(
            json!({ "code": code, "name": fake(|f| f.name()), "direction": "ltr" }),
        ))
        .await
        .assert_ok();

    disk.assert_exists(&format!("locales/{code}.png")).await;

    let stored = Locale::query()
        .filter(Locale::code.eq(&code))
        .first()
        .await?
        .expect("the locale was stored");

    app.delete(route_with("admin.settings.locales.delete", vec![stored.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok();

    disk.assert_missing(&format!("locales/{code}.png")).await;
    Ok(())
}

// Not a port: the locale form's script appends `_method` to a `FormData` that already holds the
// logo, so the field arrives after the file, where Laravel still reads it.

#[laravel::test]
async fn should_update_a_locale_whose_method_field_follows_its_logo(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let locale = Locale::factory().create().await?;

    let admin = login_as_admin().await?;

    let name = fake(|f| f.name());
    let boundary = "----BagistoLocaleBoundary";
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"logo_path[0]\"; filename=\"logo.svg\"\r\nContent-Type: image/svg+xml\r\n\r\n{svg}\r\n"
    );
    for (field, value) in [
        ("id", locale.id.to_string()),
        ("code", locale.code.clone()),
        ("name", name.clone()),
        ("direction", "ltr".to_owned()),
        ("_method", "put".to_owned()),
    ] {
        body.push_str(&format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n"
        ));
    }
    body.push_str(&format!("--{boundary}--\r\n"));

    let response = app
        .post(route("admin.settings.locales.update"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .await;

    response.assert_ok();

    app.assert_database_has("locales", json!({ "id": locale.id, "name": name }))
        .await;

    disk.assert_exists(&format!("locales/{}.svg", locale.code)).await;
    Ok(())
}

#[laravel::test]
async fn should_return_the_logo_url_with_the_locale_for_the_edit_form(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let mut locale = Locale::factory().create().await?;

    let logo_path = format!("locales/{}.svg", locale.code);

    update!(locale {
        logo_path: Some(logo_path.clone())
    })
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.settings.locales.edit", vec![locale.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response.assert_ok();

    let logo_url = response.json()["data"]["logo_url"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(logo_url.ends_with(&logo_path), "logo_url is {logo_url:?}");
    Ok(())
}
