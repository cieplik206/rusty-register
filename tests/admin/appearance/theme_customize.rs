//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/ThemeCustomizeTest.php`.

use app::events::ProductUpdated;
use app::http::middleware::preview::{CHANNEL_PARAMETER, IMAGE_THEME_PARAMETER, LOCALE_PARAMETER};
use app::models::attribute::Attribute;
use app::models::core::{Channel, ChannelTranslation, Currency, Locale};
use app::models::product::{Product, ProductAttributeValue, ProductImage};
use app::models::theme::Section;
use app::support::core::config;
use app::support::routes::{self, Param};
use app::support::theme::current_code;
use app::support::translator::trans;
use app::theme::SectionTypeEnum;
use app::theme::theme_catalog;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{
    default_channel, delete_sections_of_type, draft_options_of, locale, register_shop_theme, section_route,
    set_options, theme_route,
};
use crate::support::product::create_simple_product;
use crate::support::{
    ScreenAssertions, admin_session, login_as_admin, login_as_admin_with_permissions, route, route_with,
};

/// `installGalleryTheme($code)`: a second storefront theme, built from the default one, that no
/// channel runs yet.
fn install_gallery_theme(code: &str) -> String {
    register_shop_theme(code, json!({ "name": "Gallery" }));

    code.to_owned()
}

/// `sectionOfTheme(...)`: a live section of a theme on a channel, carrying the given options in the
/// given locale, the current one by default.
async fn section_of_theme(
    theme_code: &str,
    channel_id: u32,
    r#type: &str,
    options: Value,
    locale_code: Option<&str>,
) -> laravel::Result<Section> {
    let section = create!(Section::factory() {
        r#type: r#type,
        status: true,
        channel_id: channel_id,
        theme_code: Some(theme_code.to_owned()),
    })
    .await?;

    set_options(&section, locale_code.unwrap_or(&locale()), options).await?;

    Ok(section)
}

/// `previewCatalogProduct($themeCode)`: a storefront product with one image record, on a theme
/// whose product images carry a card template of its own.
async fn preview_catalog_product(theme_code: &str) -> laravel::Result<(Product, String)> {
    config::set(
        &format!("themes.shop.{theme_code}.customize.image_cache"),
        json!({
            "templates": { "card": "Webkul\\ImageCache\\Templates\\Large" },
            "product_images": ["card"],
        }),
    );

    let product = create_simple_product(json!({})).await?;

    let path = format!("products/{}/front.webp", product.id);

    create!(ProductImage {
        product_id: product.id,
        r#type: Some("images".to_owned()),
        path: path.clone(),
        position: 1u32,
    })
    .await?;

    Ok((product, path))
}

/// `adminSignedInBesideTheStorefront($permissions)`: an admin signed in on the admin guard alone.
/// `auth()->shouldUse('customer')` has no counterpart: each storefront request carries the
/// admin's session, which only the admin guard reads.
async fn admin_signed_in_beside_the_storefront(permissions: Option<&[&str]>) -> laravel::Result<Value> {
    let admin = match permissions {
        None => login_as_admin().await?,
        Some(permissions) => login_as_admin_with_permissions(permissions).await?,
    };

    Ok(admin_session(&admin))
}

/// `productOnChannel($channel)`: a storefront product listed on the given channel alone.
async fn product_on_channel(channel: &Channel) -> laravel::Result<Product> {
    let product = create_simple_product(json!({})).await?;

    product.channels().sync([channel.id]).await?;

    let status = Attribute::query()
        .filter(Attribute::code.eq("status"))
        .first()
        .await?
        .expect("the status attribute is seeded");

    create!(ProductAttributeValue {
        product_id: product.id,
        attribute_id: status.id,
        channel: Some(channel.code.clone()),
        boolean_value: Some(true),
        unique_id: Some(format!("{}|{}|{}", channel.code, product.id, status.id)),
    })
    .await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    Ok(product)
}

/// `route('shop.api.products.index', [...])`.
fn products_route(params: &[(&str, &str)]) -> String {
    route_with(
        "shop.api.products.index",
        params
            .iter()
            .map(|(key, value)| Param::Named((*key).to_owned(), (*value).to_owned()))
            .collect(),
    )
}

/// `previewedCatalog($channel)`: the product cards the storefront catalog lists for a request
/// naming the previewed channel, sent with the session given.
async fn previewed_catalog(app: &Application, channel: &Channel, session: Option<Value>) -> Vec<Value> {
    let mut request = app
        .get(products_route(&[
            ("sort", "created_at-desc"),
            (CHANNEL_PARAMETER, &channel.code),
        ]))
        .header("accept", "application/json");

    if let Some(session) = session {
        request = request.with_session(session);
    }

    let response = request.await;

    response.assert_ok();

    response.json()["data"].as_array().cloned().unwrap_or_default()
}

/// `collect($cards)->firstWhere('id', $id)`.
fn card_of(cards: &[Value], id: u32) -> Value {
    cards
        .iter()
        .find(|card| card["id"] == json!(id))
        .cloned()
        .unwrap_or(Value::Null)
}

/// `collect($cards)->pluck('id')`.
fn ids(cards: &[Value]) -> Vec<Value> {
    cards.iter().map(|card| card["id"].clone()).collect()
}

/// `route('shop.appearance.preview', [...])`.
fn preview_route(params: &[(&str, &str)]) -> String {
    route_with(
        "shop.appearance.preview",
        params
            .iter()
            .map(|(key, value)| Param::Named((*key).to_owned(), (*value).to_owned()))
            .collect(),
    )
}

/// `$channel->name`: the channel's name in the current locale.
async fn channel_name(channel: &Channel) -> laravel::Result<String> {
    Ok(ChannelTranslation::query()
        .filter(ChannelTranslation::channel_id.eq(channel.id))
        .filter(ChannelTranslation::locale.eq(locale()))
        .first()
        .await?
        .map(|translation| translation.name)
        .unwrap_or_default())
}

// Inactive Themes

#[laravel::test]
async fn should_send_an_installed_theme_no_channel_runs_back_to_the_gallery(app: Application) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", &code, None))
        .with_session(admin_session(&admin))
        .await
        .assert_redirect_to(route("admin.appearance.themes.index"))
        .assert_session_has(
            "warning",
            trans("admin::app.appearance.sections.index.inactive-theme", &[]),
        );
    Ok(())
}

/// `it('should refuse every theme wide write for a theme no channel runs')`.
async fn refuse_every_theme_wide_write_for_a_theme_no_channel_runs(
    app: Application,
    route_name: &str,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let admin = login_as_admin().await?;

    app.post(theme_route(route_name, &code, None))
        .with_session(admin_session(&admin))
        .json(json!({
            "name": "Anything",
            "type": SectionTypeEnum::StaticContent.value(),
        }))
        .await
        .assert_forbidden()
        .assert_json_path(
            "message",
            trans("admin::app.appearance.sections.index.inactive-theme", &[]),
        );

    assert_eq!(Section::query().filter(Section::theme_code.eq(code)).count().await?, 0);
    Ok(())
}

macro_rules! refuse_every_theme_wide_write_for_a_theme_no_channel_runs {
    ($($name:ident => $route:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                refuse_every_theme_wide_write_for_a_theme_no_channel_runs(app, $route).await
            }
        )+
    };
}

refuse_every_theme_wide_write_for_a_theme_no_channel_runs! {
    should_refuse_every_theme_wide_write_for_a_theme_no_channel_runs__dataset_create => "admin.appearance.sections.store",
    should_refuse_every_theme_wide_write_for_a_theme_no_channel_runs__dataset_publish => "admin.appearance.sections.publish",
    should_refuse_every_theme_wide_write_for_a_theme_no_channel_runs__dataset_discard => "admin.appearance.sections.discard",
}

/// `it('should refuse to act on a section whose theme its channel no longer runs')`.
async fn refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs(
    app: Application,
    action: &str,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    let section = section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::StaticContent.value(),
        json!({ "html": "<p>Stranded</p>" }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    let response = match action {
        "fields" => {
            app.get(section_route("admin.appearance.sections.fields", &section))
                .with_session(session)
                .header("accept", "application/json")
                .await
        }
        "draft" => {
            app.post(section_route("admin.appearance.sections.draft", &section))
                .with_session(session)
                .json(json!({ "options": { "html": "x" } }))
                .await
        }
        "status" => {
            app.post(section_route("admin.appearance.sections.status", &section))
                .with_session(session)
                .json(json!({ "status": false }))
                .await
        }
        "duplicate" => {
            app.post(section_route("admin.appearance.sections.duplicate", &section))
                .with_session(session)
                .json(json!({}))
                .await
        }
        "reorder" => {
            app.post(route("admin.appearance.sections.reorder"))
                .with_session(session)
                .json(json!({ "sections": [section.id] }))
                .await
        }
        "delete" => {
            app.delete(section_route("admin.appearance.sections.delete", &section))
                .with_session(session)
                .json(json!({}))
                .await
        }
        "update" => {
            app.post(section_route("admin.appearance.sections.update", &section))
                .with_session(session)
                .json(json!({
                    "name": "Moved",
                    "type": SectionTypeEnum::StaticContent.value(),
                    "sort_order": 1,
                    "channel_id": channel.id,
                    "theme_code": code,
                }))
                .await
        }
        _ => unreachable!("no such action"),
    };

    response.assert_forbidden();

    let after = Section::find(section.id).await?;

    assert!(after.is_some());

    assert_ne!(after.map(|section| section.name), Some("Moved".to_owned()));

    assert_eq!(draft_options_of(&section, &locale()).await?, None);
    Ok(())
}

macro_rules! refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs {
    ($($name:ident => $action:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs(app, $action).await
            }
        )+
    };
}

refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs! {
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__fields => "fields",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__draft => "draft",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__status => "status",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__duplicate => "duplicate",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__reorder => "reorder",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__delete => "delete",
    should_refuse_to_act_on_a_section_whose_theme_its_channel_no_longer_runs__update => "update",
}

// Active Channels

#[laravel::test]
async fn should_open_the_editor_on_a_channel_that_runs_the_theme_rather_than_the_default_one(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = create!(Channel::factory() { theme: Some(code.clone()) }).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(theme_route("admin.appearance.sections.index", &code, None))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    super::assert_editor_scoped(&response, &code, &channel.code);
    Ok(())
}

#[laravel::test]
async fn should_open_the_editor_on_the_channel_of_the_current_host_when_no_channel_is_requested(
    app: Application,
) -> laravel::Result<()> {
    let code = default_channel().await?.theme.unwrap_or_default();

    let channel = create!(Channel::factory() {
        theme: Some(code.clone()),
        hostname: Some("http://second-store.test".to_owned()),
    })
    .await?;

    let admin = login_as_admin().await?;

    let index = routes::path(
        "admin.appearance.sections.index",
        vec![Param::Named("code".to_owned(), code.clone())],
    )?;

    let response = app
        .get(format!("http://second-store.test{index}"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    super::assert_editor_scoped(&response, &code, &channel.code);
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_create_on_a_channel_that_runs_a_different_theme(app: Application) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    create!(Channel::factory() { theme: Some(code.clone()) }).await?;

    let default = default_channel().await?;

    let admin = login_as_admin().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &code,
        Some(&default.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Wrong Channel",
        "type": SectionTypeEnum::StaticContent.value(),
    }))
    .await
    .assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn should_report_a_theme_active_only_on_the_channels_that_run_it(_app: Application) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let idle = install_gallery_theme("atelier");

    let channel = create!(Channel::factory() { theme: Some(code.clone()) }).await?;

    assert!(theme_catalog::is_installed(&idle));
    assert!(!theme_catalog::is_active(&idle, None).await?);
    assert!(!theme_catalog::is_installed("not-a-theme"));
    assert!(!theme_catalog::is_active("not-a-theme", None).await?);
    assert!(theme_catalog::is_active(&code, None).await?);
    assert!(theme_catalog::is_active(&code, Some(channel.id)).await?);
    assert!(!theme_catalog::is_active(&code, Some(default_channel().await?.id)).await?);
    Ok(())
}

// Gallery Actions

#[laravel::test]
async fn should_offer_customize_only_to_an_active_theme_and_leave_previewing_to_the_editor(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(route("admin.appearance.themes.index"))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("v-if=\"theme.status === 'active'\"")
        .assert_screen_hides("appearance-preview");
    Ok(())
}

// Preview

#[laravel::test]
async fn should_preview_the_requested_theme_with_that_theme_own_sections(app: Application) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::StaticContent.value(),
        json!({ "html": "<p>Gallery hero</p>" }),
        None,
    )
    .await?;

    section_of_theme(
        channel.theme.as_deref().unwrap_or_default(),
        channel.id,
        SectionTypeEnum::StaticContent.value(),
        json!({ "html": "<p>Default hero</p>" }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(preview_route(&[("theme", &code), (CHANNEL_PARAMETER, &channel.code)]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html("<p>Gallery hero</p>")
        .assert_dont_see_html("<p>Default hero</p>");

    // `themes()->current()->code` once the request has run: the theme the last request resolved.
    assert_eq!(current_code().as_deref(), Some(code.as_str()));
    Ok(())
}

#[laravel::test]
async fn should_hand_the_layout_the_previewed_theme_footer_rather_than_the_channel_own(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    delete_sections_of_type(SectionTypeEnum::FooterLinks.value()).await?;

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::FooterLinks.value(),
        json!({ "column_1": [{ "title": "Gallery Footer Link", "url": "/gallery" }] }),
        None,
    )
    .await?;

    section_of_theme(
        channel.theme.as_deref().unwrap_or_default(),
        channel.id,
        SectionTypeEnum::FooterLinks.value(),
        json!({ "column_1": [{ "title": "Default Footer Link", "url": "/default" }] }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(preview_route(&[("theme", &code), (CHANNEL_PARAMETER, &channel.code)]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see("Gallery Footer Link")
        .assert_dont_see("Default Footer Link");

    assert_ne!(
        Channel::find_or_fail(channel.id).await?.theme.as_deref(),
        Some(code.as_str())
    );
    Ok(())
}

#[laravel::test]
async fn should_preview_an_installed_theme_no_channel_runs_yet(app: Application) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let admin = login_as_admin().await?;

    let channel = channel_name(&default_channel().await?).await?;

    // `assertSee(e($banner), false)`: the escaped banner, as `assert_see` looks for it.
    app.get(preview_route(&[("theme", &code)]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(&trans(
            "shop::app.home.index.preview-banner",
            &[("theme", "Gallery"), ("channel", &channel)],
        ));
    Ok(())
}

/// `it('should not preview a theme this installation does not have')`: the query string
/// `http_build_query(['theme' => $theme])` builds.
async fn not_preview_a_theme_this_installation_does_not_have(app: Application, query: &str) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    app.get(format!("{}?{query}", route("shop.appearance.preview")))
        .with_session(admin_session(&admin))
        .await
        .assert_not_found();
    Ok(())
}

macro_rules! not_preview_a_theme_this_installation_does_not_have {
    ($($name:ident => $query:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                not_preview_a_theme_this_installation_does_not_have(app, $query).await
            }
        )+
    };
}

not_preview_a_theme_this_installation_does_not_have! {
    should_not_preview_a_theme_this_installation_does_not_have__dataset_unknown => "theme=not-a-theme",
    should_not_preview_a_theme_this_installation_does_not_have__dataset_list => "theme%5B0%5D=default",
}

#[laravel::test]
async fn should_keep_the_preview_of_any_theme_off_limits_to_guests(app: Application) -> laravel::Result<()> {
    let theme = default_channel().await?.theme.unwrap_or_default();

    app.get(preview_route(&[("theme", &theme)])).await.assert_forbidden();
    Ok(())
}

#[laravel::test]
async fn should_name_the_previewed_theme_in_every_resized_image_url_of_the_preview(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    let image = format!("themes/{code}/sections/1/slide.webp");

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::ImageCarousel.value(),
        json!({ "images": [{ "image": image, "title": "Slide", "link": "" }] }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(preview_route(&[("theme", &code), (CHANNEL_PARAMETER, &channel.code)]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let html = response.text();

    for size in ["large", "medium", "small"] {
        assert!(html.contains(&format!("/cache/{size}@{code}/{image}")));
        assert!(!html.contains(&format!("/cache/{size}/{image}")));
    }
    Ok(())
}

#[laravel::test]
async fn should_ask_the_catalog_for_the_preview_carousels_with_the_previewed_theme_channel_and_locale_named(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::ProductCarousel.value(),
        json!({ "title": "Picks", "filters": { "sort": "name-asc" } }),
        None,
    )
    .await?;

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::CategoryCarousel.value(),
        json!({ "title": "Aisles", "filters": { "parent_id": "1" } }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    let locale = locale();

    let categories = route_with(
        "shop.api.categories.index",
        vec![
            Param::Named("parent_id".to_owned(), "1".to_owned()),
            Param::Named(IMAGE_THEME_PARAMETER.to_owned(), code.clone()),
            Param::Named(CHANNEL_PARAMETER.to_owned(), channel.code.clone()),
            Param::Named(LOCALE_PARAMETER.to_owned(), locale.clone()),
        ],
    );

    app.get(preview_route(&[("theme", &code), (CHANNEL_PARAMETER, &channel.code)]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(&products_route(&[
            ("sort", "name-asc"),
            (IMAGE_THEME_PARAMETER, &code),
            (CHANNEL_PARAMETER, &channel.code),
            (LOCALE_PARAMETER, &locale),
        ]))
        .assert_see(&categories);
    Ok(())
}

#[laravel::test]
async fn should_preview_a_channel_in_a_locale_it_offers_that_the_host_channel_does_not(
    app: Application,
) -> laravel::Result<()> {
    let locale = Locale::factory().create().await?;

    let channel = create!(Channel::factory() {
        theme: default_channel().await?.theme,
        default_locale_id: locale.id,
    })
    .await?;

    channel.locales().sync([locale.id]).await?;

    section_of_theme(
        channel.theme.as_deref().unwrap_or_default(),
        channel.id,
        SectionTypeEnum::StaticContent.value(),
        json!({ "html": "<p>Written for that locale</p>" }),
        Some(&locale.code),
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(preview_route(&[
        (CHANNEL_PARAMETER, &channel.code),
        (LOCALE_PARAMETER, &locale.code),
    ]))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_see_html("Written for that locale");
    Ok(())
}

#[laravel::test]
async fn should_render_a_carousel_whose_stored_filters_are_a_single_value_rather_than_a_list(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let channel = default_channel().await?;

    section_of_theme(
        &code,
        channel.id,
        SectionTypeEnum::ProductCarousel.value(),
        json!({ "title": "Picks", "filters": "sort" }),
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.get(preview_route(&[("theme", &code), (CHANNEL_PARAMETER, &channel.code)]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html(&format!("{IMAGE_THEME_PARAMETER}={code}"));
    Ok(())
}

#[laravel::test]
async fn should_name_the_previewed_theme_in_the_catalog_image_urls_the_preview_lists_without_caching_them(
    app: Application,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let (product, path) = preview_catalog_product(&code).await?;

    let session = admin_signed_in_beside_the_storefront(None).await?;

    let response = app
        .get(products_route(&[
            ("sort", "created_at-desc"),
            (IMAGE_THEME_PARAMETER, &code),
        ]))
        .with_session(session)
        .header("accept", "application/json")
        .await;

    response.assert_ok().assert_header("Cache-Control", "no-cache, private");

    let cards = response.json()["data"].as_array().cloned().unwrap_or_default();

    let image = card_of(&cards, product.id)["base_image"].clone();

    assert!(
        image["card_image_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/cache/card@{code}/{path}"))
    );
    assert!(
        image["small_image_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/cache/small@{code}/{path}"))
    );
    assert!(
        image["original_image_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/cache/original/{path}"))
    );
    Ok(())
}

/// `it('should not let a visitor or an admin who cannot edit sections pin the catalog images to a
/// theme')`.
async fn not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme(
    app: Application,
    permissions: Option<&[&str]>,
) -> laravel::Result<()> {
    let code = install_gallery_theme("gallery");

    let (product, path) = preview_catalog_product(&code).await?;

    let mut request = app
        .get(products_route(&[
            ("sort", "created_at-desc"),
            (IMAGE_THEME_PARAMETER, &code),
        ]))
        .header("accept", "application/json");

    if permissions.is_some() {
        request = request.with_session(admin_signed_in_beside_the_storefront(permissions).await?);
    }

    let response = request.await;

    response
        .assert_ok()
        .assert_header("Cache-Control", "max-age=60, public");

    let cards = response.json()["data"].as_array().cloned().unwrap_or_default();

    let image = card_of(&cards, product.id)["base_image"].clone();

    assert!(image.get("card_image_url").is_none());
    assert!(
        image["small_image_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/cache/small/{path}"))
    );
    Ok(())
}

macro_rules! not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme {
    ($($name:ident => $permissions:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme(app, $permissions)
                    .await
            }
        )+
    };
}

not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme! {
    should_not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme__dataset_guest => None,
    should_not_let_a_visitor_or_an_admin_who_cannot_edit_sections_pin_the_catalog_images_to_a_theme__dataset_admin_17b93e19 => Some(&["sales", "sales.orders"]),
}

#[laravel::test]
async fn should_list_the_products_of_the_previewed_channel_for_an_admin_who_may_edit_sections(
    app: Application,
) -> laravel::Result<()> {
    let channel = create!(Channel::factory() {}).await?;

    let listed = product_on_channel(&channel).await?;

    let elsewhere = create_simple_product(json!({})).await?;

    let session = admin_signed_in_beside_the_storefront(None).await?;

    let ids = ids(&previewed_catalog(&app, &channel, Some(session)).await);

    assert!(ids.contains(&json!(listed.id)));
    assert!(!ids.contains(&json!(elsewhere.id)));
    Ok(())
}

/// `it('should not let a visitor or an admin who cannot edit sections switch the catalog
/// channel')`.
async fn not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel(
    app: Application,
    permissions: Option<&[&str]>,
) -> laravel::Result<()> {
    let channel = create!(Channel::factory() {}).await?;

    let listed = create_simple_product(json!({})).await?;

    let session = match permissions {
        Some(_) => Some(admin_signed_in_beside_the_storefront(permissions).await?),
        None => None,
    };

    assert!(ids(&previewed_catalog(&app, &channel, session).await).contains(&json!(listed.id)));
    Ok(())
}

macro_rules! not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel {
    ($($name:ident => $permissions:expr),+ $(,)?) => {
        $(
            #[laravel::test]
            #[allow(non_snake_case)]
            async fn $name(app: Application) -> laravel::Result<()> {
                not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel(app, $permissions).await
            }
        )+
    };
}

not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel! {
    should_not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel__dataset_guest => None,
    should_not_let_a_visitor_or_an_admin_who_cannot_edit_sections_switch_the_catalog_channel__dataset_admin_withou_660bfd4b => Some(&["sales", "sales.orders"]),
}

#[laravel::test]
async fn should_price_the_products_of_the_previewed_channel_in_a_currency_that_channel_offers(
    app: Application,
) -> laravel::Result<()> {
    let currency = create!(Currency::factory() { symbol: Some("PRV".to_owned()) }).await?;

    let channel = create!(Channel::factory() { base_currency_id: currency.id }).await?;

    channel.currencies().sync([currency.id]).await?;

    let product = product_on_channel(&channel).await?;

    let session = admin_signed_in_beside_the_storefront(None).await?;

    let cards = previewed_catalog(&app, &channel, Some(session)).await;

    assert!(
        card_of(&cards, product.id)["min_price"]
            .as_str()
            .unwrap_or_default()
            .contains("PRV")
    );
    Ok(())
}

#[laravel::test]
async fn should_hand_the_editor_a_preview_of_the_theme_being_customized(app: Application) -> laravel::Result<()> {
    let channel = default_channel().await?;

    let theme = channel.theme.clone().unwrap_or_default();

    let admin = login_as_admin().await?;

    app.get(theme_route("admin.appearance.sections.index", &theme, None))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_see_html(&format!("theme={theme}"));
    Ok(())
}

#[laravel::test]
async fn should_name_the_channel_by_code_in_every_url_the_editor_hands_out(app: Application) -> laravel::Result<()> {
    let other = create!(Channel::factory() { theme: default_channel().await?.theme }).await?;

    let theme = other.theme.clone().unwrap_or_default();

    let admin = login_as_admin().await?;

    let response = app
        .get(theme_route(
            "admin.appearance.sections.index",
            &theme,
            Some(&other.code),
        ))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();

    let content = response.text();

    assert!(content.contains(&format!("channel={}", other.code)));
    assert!(!content.contains(&format!("channel={}", other.id)));
    Ok(())
}
