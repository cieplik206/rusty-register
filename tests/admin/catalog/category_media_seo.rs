//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/CategoryMediaSeoTest.php`.

use app::events::CategoryCreated;
use app::models::attribute::Attribute;
use app::models::category::{Category, CategoryFactory, CategoryTranslation};
use app::support::translator::{self, trans};
use laravel::http::client::Attachment;
use laravel::model::update;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::Value;

use crate::support::{ScreenAssertions, admin_session, fake, form_fields, login_as_admin, merge, route, route_with};

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `(new \Webkul\Faker\Helpers\Category)->factory()`: the data faker's category factory, which
/// gives each category its translations and dispatches `catalog.category.create.after` for it.
fn category_faker_factory() -> CategoryFactory {
    Category::factory()
        .after_creating(|category| async move {
            CategoryCreated { category }.dispatch().await?;
            Ok(())
        })
        .has_translations()
}

/// The category's translation in `locale`, which `$category->logo_alt` and `->banner_alt` read.
async fn translation(category_id: u32, locale: &str) -> laravel::Result<CategoryTranslation> {
    CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category_id))
        .filter(CategoryTranslation::locale.eq(locale))
        .first_or_fail()
        .await
}

/// `makeCategoryWithLogo()`: a category whose logo and banner files exist on the storage disk.
async fn make_category_with_logo() -> laravel::Result<Category> {
    let mut category = category_faker_factory().create().await?;

    let logo_path = format!("categories/{}/kd83nfhs.webp", category.id);
    let banner_path = format!("categories/{}/pw81mcka.webp", category.id);

    update!(category {
        logo_path: Some(logo_path.clone()),
        banner_path: Some(banner_path.clone()),
    })
    .await?;

    storage::put(&logo_path, "logo-contents").await?;

    storage::put(&banner_path, "banner-contents").await?;

    Ok(category)
}

/// `categoryUpdatePayload($category, $extra)`: the payload that updates a category, with the given
/// fields overriding the defaults.
async fn category_update_payload(category: &Category, extra: Value) -> laravel::Result<Value> {
    let slug = translation(category.id, &translator::locale()).await?.slug;
    let attributes: Vec<u32> = Attribute::query()
        .filter(Attribute::is_filterable.eq(true))
        .pluck(Attribute::id)
        .await?;

    Ok(merge(
        json!({
            "en": {
                "name": fake(|fake| fake.name()),
                "description": fake(|fake| fake.paragraph()).chars().take(50).collect::<String>(),
                "slug": slug,
            },
            "locale": translator::default_locale(),
            "attributes": attributes,
            "position": 1,
        }),
        extra,
    ))
}

// Edit Page

#[laravel::test]
async fn should_render_the_seo_drawer_on_the_category_edit_page(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let category = make_category_with_logo().await?;

    let admin = login_as_admin().await?;

    app.get(route_with("admin.catalog.categories.edit", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_screen_shows("logo_meta")
        .assert_screen_shows("banner_meta")
        .assert_screen_shows(&trans("admin::app.components.media.images.seo.alt-text", &[]));
    Ok(())
}

// Saving Image Meta

#[laravel::test]
async fn should_save_the_alt_text_of_the_category_logo_and_banner(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let category = make_category_with_logo().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            category_update_payload(
                &category,
                json!({
                    "logo_path": { "logo_path": "" },
                    "logo_meta": { "logo_path": { "alt_text": "Winter collection logo" } },
                    "banner_path": { "banner_path": "" },
                    "banner_meta": { "banner_path": { "alt_text": "Winter collection banner" } },
                }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    let category_translation = translation(category.id, &translator::locale()).await?;

    assert_eq!(category_translation.logo_alt.as_deref(), Some("Winter collection logo"));

    assert_eq!(
        category_translation.banner_alt.as_deref(),
        Some("Winter collection banner")
    );
    Ok(())
}

#[laravel::test]
async fn should_rename_the_category_logo_file(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let category = make_category_with_logo().await?;

    let original_path = category.logo_path.clone().unwrap_or_default();

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            category_update_payload(
                &category,
                json!({
                    "logo_path": { "logo_path": "" },
                    "logo_meta": { "logo_path": { "file_name": "Winter Collection Logo" } },
                    "banner_path": { "banner_path": "" },
                }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    let expected = format!("categories/{}/winter-collection-logo.webp", category.id);

    assert_eq!(
        Category::find_or_fail(category.id).await?.logo_path,
        Some(expected.clone())
    );

    disk.assert_exists(&expected).await;

    disk.assert_missing(&original_path).await;
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_name_a_newly_uploaded_category_logo_after_the_requested_file_name(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let category = category_faker_factory().create().await?;

    let admin = login_as_admin().await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("logo_path[image_0]", Attachment::fake_image("DSC_0002.png", 20, 20))
        .form(form_fields(
            category_update_payload(
                &category,
                json!({
                    "logo_meta": {
                        "image_0": {
                            "alt_text": "Winter collection logo",
                            "file_name": "Winter Collection Logo",
                        },
                    },
                }),
            )
            .await?,
        ))
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    let fresh = Category::find_or_fail(category.id).await?;

    assert_eq!(
        fresh.logo_path,
        Some(format!("categories/{}/winter-collection-logo.webp", fresh.id))
    );

    assert_eq!(
        translation(fresh.id, &translator::locale()).await?.logo_alt.as_deref(),
        Some("Winter collection logo")
    );

    disk.assert_exists(&fresh.logo_path.unwrap_or_default()).await;
    Ok(())
}

// Validation And Removal

#[laravel::test]
async fn should_reject_a_category_alt_text_longer_than_the_column_allows(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let category = make_category_with_logo().await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            category_update_payload(
                &category,
                json!({
                    "logo_path": { "logo_path": "" },
                    "logo_meta": { "logo_path": { "alt_text": "a".repeat(256) } },
                }),
            )
            .await?,
        )
        .await
        .assert_unprocessable();
    Ok(())
}

#[laravel::test]
async fn should_drop_the_alt_text_when_the_category_image_is_removed(app: Application) -> laravel::Result<()> {
    let _disk = fake_default_disk()?;

    let category = make_category_with_logo().await?;

    let mut category_translation = translation(category.id, "en").await?;

    update!(category_translation {
        logo_alt: Some("Winter collection logo".to_owned()),
    })
    .await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.categories.update", vec![category.id.into()]))
        .with_session(admin_session(&admin))
        .json(
            category_update_payload(
                &category,
                json!({
                    "banner_path": { "banner_path": "" },
                }),
            )
            .await?,
        )
        .await
        .assert_redirect_to(route("admin.catalog.categories.index"));

    assert_eq!(Category::find_or_fail(category.id).await?.logo_path, None);

    assert_eq!(translation(category.id, &translator::locale()).await?.logo_alt, None);
    Ok(())
}
