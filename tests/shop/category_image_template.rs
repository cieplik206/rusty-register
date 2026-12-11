//! Port of `packages/Webkul/Shop/tests/Feature/CategoryImageTemplateTest.php`.

use app::image_cache::{self, InvalidTemplate, Large, Medium, PRODUCT_IMAGES, Small, Template};
use app::models::category::{Category, CategoryTranslation};
use app::models::core::Channel;
use app::shop::resources::category_resource;
use app::support::routes::Param;
use app::support::{core, exceptions, php, storage as remote_storage, translator};
use laravel::model::{create, update};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::fixtures::image_cache::{self as fixtures, CategoryCard, ProductCard};
use crate::fixtures::images::{fake_image, has_key, keys, pairs, url};
use crate::support::product::default_channel;
use crate::support::shop::Shopper;
use crate::support::{merge, route_with};

/// `channelRunningCategoryTemplates($code, $templates, $categoryImages, $productImages)`: a
/// storefront theme with image templates and a category image list, run by a channel on its own
/// host. PHP defaults both image lists to `[]`.
async fn channel_running_category_templates(
    code: &str,
    templates: Value,
    category_images: Value,
    product_images: Value,
) -> laravel::Result<Channel> {
    image_cache::configure(
        &format!("themes.shop.{code}"),
        merge(
            image_cache::configured("themes.shop.default"),
            json!({
                "name": php::ucfirst(code),
                "customize": {
                    "image_cache": {
                        "templates": templates,
                        "product_images": product_images,
                        "category_images": category_images,
                    },
                },
            }),
        ),
    );

    create!(Channel::factory() {
        theme: code,
        hostname: format!("http://{code}.test"),
    })
    .await
}

/// `categoryOn($channel, $category)`: the category as the storefront category resource hands it
/// out on a channel.
async fn category_on(channel: &Channel, category: &Category) -> laravel::Result<Value> {
    core::refresh().await?.set_current_channel(channel.id);

    let category = category
        .fresh()
        .await?
        .ok_or_else(|| laravel::Error::msg(format!("Category [{}] no longer exists.", category.id)))?;

    Ok(Value::Object(category_resource(&category).await?))
}

struct Bench {
    disk: FakeDisk,
    category: Category,
    logo_path: String,
    banner_path: String,
}

/// `beforeEach`.
async fn before_each(app: &Application) -> laravel::Result<Bench> {
    fixtures::register();

    let disk = storage::fake(&app.config().filesystems.default)?;

    image_cache::configure(
        "imagecache.templates",
        json!({
            "small": Small::CLASS,
            "medium": Medium::CLASS,
            "large": Large::CLASS,
        }),
    );

    let mut category = Category::factory().create().await?;

    let logo_path = format!("categories/{}/logo.png", category.id);

    let banner_path = format!("categories/{}/banner.png", category.id);

    for path in [&logo_path, &banner_path] {
        disk.put(path, fake_image("source.png", 400, 300).await?).await?;
    }

    create!(CategoryTranslation {
        category_id: category.id,
        locale: translator::locale(),
        name: format!("Summer Edit {}", category.id),
        slug: format!("summer-edit-{}", category.id),
        logo_alt: "Summer logo",
    })
    .await?;

    update!(category {
        logo_path: logo_path.clone(),
        banner_path: banner_path.clone(),
    })
    .await?;

    Ok(Bench {
        disk,
        category,
        logo_path,
        banner_path,
    })
}

// ============================================================================
// Theme Templates
// ============================================================================

#[laravel::test]
async fn should_give_a_category_image_the_core_sizes_and_the_original_exactly_as_before_when_the_theme_lists_nothing(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let category = category_on(
        &channel_running_category_templates("plain", Value::Null, json!([]), json!([])).await?,
        &bench.category,
    )
    .await?;

    assert_eq!(
        pairs(&category["logo"]),
        pairs(&json!({
            "small_image_url": url(&format!("cache/small/{}", bench.logo_path)),
            "medium_image_url": url(&format!("cache/medium/{}", bench.logo_path)),
            "large_image_url": url(&format!("cache/large/{}", bench.logo_path)),
            "original_image_url": url(&format!("cache/original/{}", bench.logo_path)),
            "alt": "Summer logo",
        }))
    );
    assert_eq!(
        keys(&category["banner"]),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "original_image_url",
            "alt"
        ])
    );
    assert_eq!(
        category["banner"]["alt"],
        json!(format!("Summer Edit {}", bench.category.id))
    );

    Ok(())
}

#[laravel::test]
async fn should_give_a_category_logo_and_banner_a_url_for_a_template_the_theme_lists_for_category_images(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_category_templates(
        "fashion",
        json!({ "category_card": CategoryCard::CLASS }),
        json!(["category_card"]),
        json!([]),
    )
    .await?;

    let category = category_on(&channel, &bench.category).await?;

    assert_eq!(
        keys(&category["logo"]),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "category_card_image_url",
            "original_image_url",
            "alt",
        ])
    );
    assert_eq!(
        category["logo"]["category_card_image_url"],
        json!(url(&format!("cache/category_card/{}", bench.logo_path)))
    );
    assert_eq!(
        category["banner"]["category_card_image_url"],
        json!(url(&format!("cache/category_card/{}", bench.banner_path)))
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_templates_listed_for_product_images_out_of_category_images_and_category_ones_out_of_product_images(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_category_templates(
        "fashion",
        json!({ "category_card": CategoryCard::CLASS, "product_card": ProductCard::CLASS }),
        json!(["category_card"]),
        json!(["product_card"]),
    )
    .await?;

    let category = category_on(&channel, &bench.category).await?;

    assert!(has_key(&category["logo"], "category_card_image_url"));
    assert!(!has_key(&category["logo"], "product_card_image_url"));
    assert_eq!(
        image_cache::registry().await?.listed(Some("fashion"), PRODUCT_IMAGES),
        vec!["product_card".to_owned()]
    );

    Ok(())
}

#[laravel::test]
async fn should_not_add_a_template_to_category_images_that_the_theme_registers_but_does_not_list(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_category_templates(
        "fashion",
        json!({ "category_card": CategoryCard::CLASS }),
        json!([]),
        json!([]),
    )
    .await?;

    assert!(!has_key(
        &category_on(&channel, &bench.category).await?["logo"],
        "category_card_image_url"
    ));

    Ok(())
}

#[laravel::test]
async fn should_give_each_channel_the_category_images_of_the_theme_it_runs(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let fashion = channel_running_category_templates(
        "fashion",
        json!({ "category_card": CategoryCard::CLASS }),
        json!(["category_card"]),
        json!([]),
    )
    .await?;

    let plain = channel_running_category_templates(
        "plain",
        json!({ "category_card": CategoryCard::CLASS }),
        json!([]),
        json!([]),
    )
    .await?;

    assert!(has_key(
        &category_on(&fashion, &bench.category).await?["logo"],
        "category_card_image_url"
    ));
    assert!(!has_key(
        &category_on(&plain, &bench.category).await?["logo"],
        "category_card_image_url"
    ));

    Ok(())
}

// ============================================================================
// Invalid Templates
// ============================================================================

#[laravel::test]
async fn should_skip_and_report_a_category_image_name_that_is_not_a_registered_template(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    let channel = channel_running_category_templates(
        "broken",
        json!({ "category_card": CategoryCard::CLASS }),
        json!(["missing", "category_card", "category_card"]),
        json!([]),
    )
    .await?;

    assert_eq!(
        keys(&category_on(&channel, &bench.category).await?["logo"]),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "category_card_image_url",
            "original_image_url",
            "alt",
        ])
    );

    reported.assert_reported_where(|exception: &InvalidTemplate| {
        exception.message().contains("[missing]") && exception.message().contains("category_images")
    });

    Ok(())
}

// ============================================================================
// Missing Files
// ============================================================================

#[laravel::test]
async fn should_leave_out_the_image_of_a_category_whose_file_is_gone(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    bench.disk.delete(&bench.logo_path).await?;

    let category = category_on(&default_channel().await?, &bench.category).await?;

    assert!(!has_key(&category, "logo"));
    assert!(has_key(&category, "banner"));

    Ok(())
}

// ============================================================================
// Remote Disks
// ============================================================================

#[laravel::test]
async fn should_size_every_category_image_through_the_image_cache_on_a_disk_that_is_not_local(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    remote_storage::fake_remote_default_disk(|path| format!("https://cdn.example.com/{path}"));

    let channel = channel_running_category_templates(
        "fashion",
        json!({ "category_card": CategoryCard::CLASS }),
        json!(["category_card"]),
        json!([]),
    )
    .await?;

    assert_eq!(
        pairs(&category_on(&channel, &bench.category).await?["logo"]),
        pairs(&json!({
            "small_image_url": url(&format!("cache/small/{}", bench.logo_path)),
            "medium_image_url": url(&format!("cache/medium/{}", bench.logo_path)),
            "large_image_url": url(&format!("cache/large/{}", bench.logo_path)),
            "category_card_image_url": url(&format!("cache/category_card/{}", bench.logo_path)),
            "original_image_url": url(&format!("cache/original/{}", bench.logo_path)),
            "alt": "Summer logo",
        }))
    );

    Ok(())
}

// ============================================================================
// Storefront API
// ============================================================================

#[laravel::test]
async fn should_carry_the_theme_category_images_into_the_storefront_category_api(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure(
        &format!(
            "themes.shop.{}.customize.image_cache",
            default_channel().await?.theme.unwrap_or_default()
        ),
        json!({
            "templates": { "category_card": CategoryCard::CLASS },
            "category_images": ["category_card"],
        }),
    );

    // Core::clearResolvedInstance: each request resolves its channel afresh.
    let response = Shopper::new(&app)
        .get_json(route_with(
            "shop.api.categories.index",
            vec![Param::Named(
                "name".into(),
                format!("Summer Edit {}", bench.category.id),
            )],
        ))
        .await;

    response.assert_ok();

    let listed = response.json()["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|category| category["id"] == json!(bench.category.id))
        .cloned()
        .unwrap_or(Value::Null);

    assert!(
        listed["logo"]["category_card_image_url"]
            .as_str()
            .is_some_and(|url| url.ends_with(&format!("/cache/category_card/{}", bench.logo_path)))
    );
    assert!(
        listed["banner"]["small_image_url"]
            .as_str()
            .is_some_and(|url| url.ends_with(&format!("/cache/small/{}", bench.banner_path)))
    );

    Ok(())
}
