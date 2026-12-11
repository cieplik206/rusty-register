//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/AttributeSwatchSeoTest.php`.

use app::attribute::attribute_options::{self, AttributeOptionData, SWATCH_DIRECTORY, SwatchValue};
use app::models::attribute::{Attribute, AttributeOption, AttributeOptionTranslation};
use app::support::routes::Param;
use app::support::translator;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{admin_session, fake, form_fields, login_as_admin, route, route_with};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `makeSwatchAttribute($swatchType)`: a select attribute whose options carry swatches of the type.
async fn make_swatch_attribute(swatch_type: &str) -> laravel::Result<Attribute> {
    create!(Attribute::factory() {
        r#type: "select",
        swatch_type: swatch_type,
    })
    .await
}

/// `makeImageSwatchOption()`: an image swatch attribute with one option that points at a swatch
/// file.
async fn make_image_swatch_option() -> laravel::Result<AttributeOption> {
    let option = create!(AttributeOption {
        attribute_id: make_swatch_attribute("image").await?.id,
        admin_name: "Blue",
        sort_order: 1,
        swatch_value: format!("{SWATCH_DIRECTORY}/kw82ndlq.png"),
    })
    .await?;

    storage::put(option.swatch_value.as_deref().unwrap_or_default(), "swatch-contents").await?;

    Ok(option)
}

/// `swatchAttributePayload($code, $swatchType, $optionKey, $swatchValue)` without its swatch
/// value: the fields of an attribute form whose single option carries a swatch. The caller sends
/// the swatch value at `options[$optionKey][swatch_value]`.
fn swatch_attribute_payload(code: &str, swatch_type: &str, option_key: &str) -> Value {
    json!({
        "admin_name": "Colour",
        "code": code,
        "type": "select",
        "swatch_type": swatch_type,
        "options": {
            option_key: {
                "admin_name": "Blue",
                "sort_order": 1,
            },
        },
    })
}

/// `$option->fresh()`.
async fn fresh(option: &AttributeOption) -> laravel::Result<AttributeOption> {
    AttributeOption::find_or_fail(option.id).await
}

/// `$option->translate($locale)`.
async fn translation(option: &AttributeOption, locale: &str) -> laravel::Result<AttributeOptionTranslation> {
    AttributeOptionTranslation::query()
        .filter(AttributeOptionTranslation::attribute_option_id.eq(option.id))
        .filter(AttributeOptionTranslation::locale.eq(locale))
        .first_or_fail()
        .await
}

/// `Str::lower(Str::random(10))`.
fn random_lowercase() -> String {
    fake(|fake| fake.alphanumeric(10)).to_lowercase()
}

// Alt Text

#[laravel::test]
async fn should_save_the_alt_text_of_a_swatch_image(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let option = make_image_swatch_option().await?;

    attribute_options::update(
        AttributeOptionData {
            swatch_alt: Some("Blue fabric swatch".into()),
            ..Default::default()
        },
        option.id,
    )
    .await?;

    assert_eq!(
        translation(&fresh(&option).await?, &translator::locale())
            .await?
            .swatch_alt,
        Some("Blue fabric swatch".to_owned())
    );
    Ok(())
}

#[laravel::test]
async fn should_keep_the_swatch_alt_text_of_each_locale_apart(_app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let option = make_image_swatch_option().await?;

    translator::set_locale("en");

    attribute_options::update(
        AttributeOptionData {
            swatch_alt: Some("Blue fabric swatch".into()),
            ..Default::default()
        },
        option.id,
    )
    .await?;

    translator::set_locale("fr");

    attribute_options::update(
        AttributeOptionData {
            swatch_alt: Some("Échantillon de tissu bleu".into()),
            ..Default::default()
        },
        option.id,
    )
    .await?;

    translator::set_locale("en");

    let option = fresh(&option).await?;

    assert_eq!(
        translation(&option, "en").await?.swatch_alt,
        Some("Blue fabric swatch".to_owned())
    );
    assert_eq!(
        translation(&option, "fr").await?.swatch_alt,
        Some("Échantillon de tissu bleu".to_owned())
    );
    Ok(())
}

// Renaming

#[laravel::test]
async fn renaming_an_unreadable_png_keeps_the_referenced_source(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;
    let option = make_image_swatch_option().await?;
    let source = option.swatch_value.as_deref().unwrap();
    storage::put(source, b"\x89PNG\r\n\x1a\ntruncated".to_vec()).await?;
    let result = attribute_options::update(
        AttributeOptionData {
            swatch_file_name: Some("new".into()),
            ..Default::default()
        },
        option.id,
    )
    .await;
    assert!(result.is_err());
    assert_eq!(fresh(&option).await?.swatch_value, option.swatch_value);
    disk.assert_exists(source).await;
    disk.assert_missing(&format!("{SWATCH_DIRECTORY}/new.png")).await;
    Ok(())
}

#[laravel::test]
async fn should_rename_a_swatch_image_while_keeping_its_extension(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let option = make_image_swatch_option().await?;

    let original_path = option.swatch_value.clone().unwrap_or_default();

    attribute_options::update(
        AttributeOptionData {
            swatch_file_name: Some("Blue Fabric Swatch".into()),
            ..Default::default()
        },
        option.id,
    )
    .await?;

    let expected = format!("{SWATCH_DIRECTORY}/blue-fabric-swatch.png");

    assert_eq!(fresh(&option).await?.swatch_value, Some(expected.clone()));

    disk.assert_exists(&expected).await;

    disk.assert_missing(&original_path).await;
    Ok(())
}

#[laravel::test]
async fn should_never_rename_a_colour_swatch_which_holds_a_value_rather_than_a_path(
    _app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let option = create!(AttributeOption {
        attribute_id: make_swatch_attribute("color").await?.id,
        admin_name: "Blue",
        sort_order: 1,
        swatch_value: "#0000ff",
    })
    .await?;

    attribute_options::update(
        AttributeOptionData {
            swatch_file_name: Some("Blue Fabric Swatch".into()),
            ..Default::default()
        },
        option.id,
    )
    .await?;

    assert_eq!(fresh(&option).await?.swatch_value, Some("#0000ff".to_owned()));
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_name_a_newly_uploaded_swatch_after_the_requested_file_name(_app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let created = attribute_options::create(AttributeOptionData {
        attribute_id: Some(make_swatch_attribute("image").await?.id),
        admin_name: Some("Blue".into()),
        sort_order: Some(1),
        swatch_value: Some(SwatchValue::Upload(Attachment::fake_image("DSC_0004.png", 20, 20))),
        swatch_file_name: Some("Blue Fabric Swatch".into()),
        swatch_alt: Some("Blue fabric swatch".into()),
    })
    .await?;

    let option = fresh(&created).await?;

    assert_eq!(
        option.swatch_value,
        Some(format!("{SWATCH_DIRECTORY}/blue-fabric-swatch.webp"))
    );
    assert_eq!(
        translation(&option, &translator::locale()).await?.swatch_alt,
        Some("Blue fabric swatch".to_owned())
    );

    disk.assert_exists(option.swatch_value.as_deref().unwrap_or_default())
        .await;
    Ok(())
}

#[laravel::test]
async fn should_store_an_uploaded_swatch_as_webp_whatever_extension_its_name_carries(
    _app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    // `UploadedFile::fake()->image('shell.php', 20, 20)`: a 20x20 PNG named `shell.php`.
    let option = attribute_options::create(AttributeOptionData {
        attribute_id: Some(make_swatch_attribute("image").await?.id),
        admin_name: Some("Blue".into()),
        sort_order: Some(1),
        swatch_value: Some(SwatchValue::Upload(
            Attachment::fake_image("shell.png", 20, 20).named("shell.php"),
        )),
        swatch_file_name: Some("shell.php".into()),
        ..Default::default()
    })
    .await?;

    assert_eq!(
        fresh(&option).await?.swatch_value,
        Some(format!("{SWATCH_DIRECTORY}/shell.webp"))
    );
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_swatch_upload_that_is_not_an_image_when_an_attribute_is_created(
    app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let code = format!("swatch_{}", random_lowercase());

    let admin = login_as_admin().await?;

    // `postJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        // `UploadedFile::fake()->createWithContent('shell.php', '<?php echo 1;')`.
        .attach(
            "options[option_0][swatch_value]",
            Attachment::from_data("<?php echo 1;", "shell.php"),
        )
        .form(form_fields(swatch_attribute_payload(&code, "image", "option_0")))
        .await
        .assert_unprocessable()
        .assert_invalid(&["options.option_0.swatch_value"]);

    app.assert_database_missing("attributes", json!({ "code": code })).await;

    let files: Vec<String> = storage::all_files(SWATCH_DIRECTORY)?.try_collect().await?;

    assert!(files.is_empty(), "expected no swatch files, found {files:?}");
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_swatch_upload_that_is_not_an_image_when_an_attribute_is_updated(
    app: Application,
) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let option = make_image_swatch_option().await?;

    let admin = login_as_admin().await?;

    let attribute = Attribute::find_or_fail(option.attribute_id).await?;
    let option_key = option.id.to_string();

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route_with(
        "admin.catalog.attributes.update",
        vec![Param::from(option.attribute_id)],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    // `UploadedFile::fake()->createWithContent('shell.php', '<?php echo 1;')`.
    .attach(
        &format!("options[{option_key}][swatch_value]"),
        Attachment::from_data("<?php echo 1;", "shell.php"),
    )
    .form(form_fields(swatch_attribute_payload(
        &attribute.code,
        "image",
        &option_key,
    )))
    .await
    .assert_unprocessable()
    .assert_invalid(&[format!("options.{option_key}.swatch_value").as_str()]);

    assert_eq!(
        fresh(&option).await?.swatch_value,
        Some(format!("{SWATCH_DIRECTORY}/kw82ndlq.png"))
    );
    Ok(())
}

#[laravel::test]
async fn should_keep_accepting_a_colour_swatch_value_which_is_not_an_upload(app: Application) -> laravel::Result<()> {
    let code = format!("swatch_{}", random_lowercase());

    let admin = login_as_admin().await?;

    let mut payload = swatch_attribute_payload(&code, "color", "option_0");
    payload["options"]["option_0"]["swatch_value"] = json!("#0000ff");

    app.post(route("admin.catalog.attributes.store"))
        .with_session(admin_session(&admin))
        .json(payload)
        .await
        .assert_redirect_to(route("admin.catalog.attributes.index"));

    let mut attribute = Attribute::query()
        .filter(Attribute::code.eq(code.as_str()))
        .first_or_fail()
        .await?;

    attribute.load(Attribute::options).await?;

    assert_eq!(
        attribute.options.first().and_then(|option| option.swatch_value.clone()),
        Some("#0000ff".to_owned())
    );
    Ok(())
}
