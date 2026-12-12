//! Port of `packages/Webkul/Admin/tests/Feature/Configuration/ConfigurationTest.php`.

use app::models::core::CoreConfig;
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `route('admin.configuration.index', [$slug, $slug2])`.
fn section(slug: &str, slug2: &str) -> String {
    route_with("admin.configuration.index", vec![slug.into(), slug2.into()])
}

/// `route('admin.configuration.store', [$slug, $slug2])`.
fn store(slug: &str, slug2: &str) -> String {
    route_with("admin.configuration.store", vec![slug.into(), slug2.into()])
}

/// `route('admin.configuration.download', [$slug, $slug2, $path])`.
fn download(slug: &str, slug2: &str, path: &str) -> String {
    route_with(
        "admin.configuration.download",
        vec![slug.into(), slug2.into(), path.into()],
    )
}

// Index

#[laravel::test]
async fn should_return_the_configuration_page_of_a_known_section(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(section("general", "design"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_not_find_a_section_whose_group_is_unknown(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(section("general-test", "general"))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_not_find_a_section_unknown_within_a_known_group(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(section("general", "general-test"))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_list_every_section_when_no_section_is_asked_for(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.configuration.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.configuration.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_configuration_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.configuration.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store — Shipping And Payment Guards

#[laravel::test]
async fn should_refuse_a_shipping_configuration_that_disables_every_carrier(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|f| f.sentence());

    app.post(store("sales", "carriers"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "carriers": {
                    "flatrate": { "active": 0, "title": title },
                    "free": { "active": 0 },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("admin::app.configuration.index.enable-at-least-one-shipping", &[]),
        );

    app.assert_database_missing(
        "core_config",
        json!({ "code": "sales.carriers.flatrate.title", "value": title }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_save_a_shipping_configuration_that_keeps_one_carrier_enabled(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|f| f.sentence());

    app.post(store("sales", "carriers"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "carriers": {
                    "flatrate": { "active": 1, "title": title },
                    "free": { "active": 0 },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    app.assert_database_has(
        "core_config",
        json!({ "code": "sales.carriers.flatrate.title", "value": title }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_payment_configuration_that_disables_every_method(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|f| f.sentence());

    app.post(store("sales", "payment_methods"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "payment_methods": {
                    "cashondelivery": { "active": 0, "title": title },
                    "moneytransfer": { "active": 0 },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has(
            "error",
            trans("admin::app.configuration.index.enable-at-least-one-payment", &[]),
        );

    app.assert_database_missing(
        "core_config",
        json!({ "code": "sales.payment_methods.cashondelivery.title", "value": title }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_save_a_payment_configuration_that_keeps_one_method_enabled(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|f| f.sentence());

    app.post(store("sales", "payment_methods"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "payment_methods": {
                    "cashondelivery": { "active": 1, "title": title },
                    "moneytransfer": { "active": 0 },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    app.assert_database_has(
        "core_config",
        json!({ "code": "sales.payment_methods.cashondelivery.title", "value": title }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_save_payment_settings_without_any_payment_package(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let title = fake(|f| f.sentence());

    // Settings left from methods whose packages are not installed: no method is active, and
    // nothing keeps them from being saved.
    app.post(store("sales", "payment_methods"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "payment_methods": {
                    "cashondelivery": { "active": 0, "title": title },
                    "moneytransfer": { "active": 0 },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    app.assert_database_has(
        "core_config",
        json!({ "code": "sales.payment_methods.cashondelivery.title", "value": title }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_save_payment_settings_while_every_installed_method_is_off(app: Application) -> laravel::Result<()> {
    crate::support::set_config(&[
        ("sales.payment_methods.cashondelivery.active", json!("0")),
        ("sales.payment_methods.moneytransfer.active", json!("0")),
    ])
    .await?;

    let admin = login_as_admin().await?;

    let instructions = fake(|f| f.sentence());

    app.post(store("sales", "payment_methods"))
        .with_session(admin_session(&admin))
        .json(json!({
            "sales": {
                "payment_methods": {
                    "cashondelivery": { "active": 0, "instructions": instructions },
                },
            },
        }))
        .await
        .assert_redirect()
        .assert_session_has("success", trans("admin::app.configuration.index.save-message", &[]));

    app.assert_database_has(
        "core_config",
        json!({ "code": "sales.payment_methods.cashondelivery.instructions", "value": instructions }),
    )
    .await;
    Ok(())
}

// Download

#[laravel::test]
async fn should_download_an_uploaded_configuration_file(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(&laravel::config().filesystems.default)?;

    disk.put("configurations/logo.png", "file-contents").await?;

    create!(CoreConfig::factory() {
        code: "general.design.admin_logo.logo_image".to_owned(),
        value: "configurations/logo.png".to_owned(),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(download("general", "design", "logo.png"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_download("logo.png");
    Ok(())
}

#[laravel::test]
async fn should_not_find_a_configuration_file_that_was_never_uploaded(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(download("general", "general", "wffe"))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_not_find_a_configuration_file_missing_from_the_disk(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(&laravel::config().filesystems.default)?;

    create!(CoreConfig::factory() {
        code: "general.design.admin_logo.logo_image".to_owned(),
        value: "configurations/missing.png".to_owned(),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.get(download("general", "design", "missing.png"))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

// Dependent Fields

#[laravel::test]
async fn should_save_a_dependent_field_while_its_depend_condition_is_met(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(section("general", "gdpr"))
        .with_session(admin_session(&admin))
        .json(json!({
            "general": {
                "gdpr": {
                    "agreement": {
                        "enabled": "1",
                        "agreement_label": "I agree, truly.",
                    },
                },
            },
        }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "core_config",
        json!({ "code": "general.gdpr.agreement.agreement_label", "value": "I agree, truly." }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_not_save_a_dependent_field_while_its_depend_condition_is_off(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.post(section("general", "gdpr"))
        .with_session(admin_session(&admin))
        .json(json!({
            "general": {
                "gdpr": {
                    "agreement": {
                        "enabled": "0",
                        "agreement_label": "",
                    },
                },
            },
        }))
        .await
        .assert_redirect();

    app.assert_database_missing(
        "core_config",
        json!({ "code": "general.gdpr.agreement.agreement_label" }),
    )
    .await;
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_store_a_logo_image_the_form_uploads_beside_its_other_fields(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(&laravel::config().filesystems.default)?;

    let admin = login_as_admin().await?;

    app.post(store("general", "design"))
        .with_session(admin_session(&admin))
        .attach(
            "general[design][admin_logo][logo_image]",
            Attachment::fake_image("logo.png", 20, 10),
        )
        .form([
            ("channel", "default"),
            ("locale", "en"),
            ("general[design][categories][category_view]", "sidebar"),
        ])
        .await
        .assert_redirect();

    let logo = CoreConfig::query()
        .filter(CoreConfig::code.eq("general.design.admin_logo.logo_image"))
        .first()
        .await?
        .expect("the logo is saved");

    assert!(disk.exists(&logo.value).await?, "the logo is stored at {}", logo.value);
    Ok(())
}
