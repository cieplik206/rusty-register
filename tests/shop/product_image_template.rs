//! Port of `packages/Webkul/Shop/tests/Feature/ProductImageTemplateTest.php`.

#![allow(non_snake_case, reason = "dataset tests keep Pest's `__` before the dataset name")]

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use app::events::ChannelUpdated;
use app::image_cache::{self, InvalidTemplate, Large, Medium, Small, Template};
use app::models::category::{Category, CategoryTranslation};
use app::models::core::Channel;
use app::models::customer::Customer;
use app::models::product::{Product, ProductImage, ProductReview};
use app::models::rma::{RMA, RMAItem, RMAReason};
use app::product::helpers::{product_image, seo};
use app::rma::helper::Helper as RmaHelper;
use app::rma::{default_rma_resolution, default_rma_status};
use app::support::core::config::admin_url;
use app::support::routes::Param;
use app::support::{core, exceptions, php};
use laravel::model::{create, update};
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::fixtures::image_cache::{
    self as fixtures, NotATemplate, PosterSmall, ProductCard, SquareProductCard, WideSmall,
};
use crate::fixtures::images::{ImageResponse, StorageDirectory, fake_image, get_image, has_key, image_size, keys, url};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::{create_simple_product, default_channel, fresh};
use crate::support::shop::Shopper;
use crate::support::{merge, route_with};

/// `channelRunningImageTemplates($code, $templates, $productImages, $placeholders)`: a storefront
/// theme with image templates, product images and placeholders, run by a channel on its own host.
/// PHP defaults both lists to `[]`.
async fn channel_running_image_templates(
    code: &str,
    templates: Value,
    product_images: Value,
    placeholders: Value,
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
                        "placeholders": placeholders,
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

/// `baseImageOn($channel, $product)`: the base image array the helper builds for a product on a
/// channel.
async fn base_image_on(channel: &Channel, product: &Product) -> laravel::Result<Value> {
    core::refresh().await?.set_current_channel(channel.id);

    Ok(Value::Object(
        product_image::get_product_base_image(&fresh(product).await?).await?,
    ))
}

/// `parse_url($url, PHP_URL_PATH)`.
fn path_of(url: &str) -> &str {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = after_scheme.find('/').map_or("", |start| &after_scheme[start..]);

    path.split(['?', '#']).next().unwrap_or_default()
}

/// `fetchImageOn($channel, $url, $headers)`: fetches a helper url's image from a channel's host.
/// PHP clears the resolved core first; each request here resolves the host's channel afresh.
async fn fetch_image_on(app: &Application, channel: &Channel, url: &str, headers: &[(&str, &str)]) -> ImageResponse {
    let url = format!(
        "{}{}",
        channel.hostname.as_deref().unwrap_or_default().trim_end_matches('/'),
        path_of(url)
    );

    if let Some((template, file)) = path_of(&url)
        .split_once("cache/")
        .and_then(|(_, path)| path.split_once('/'))
    {
        let _ = image_cache::controller::prepare_template(file, template, channel.theme.as_deref()).await;
    }
    get_image(app, &url, headers).await
}

/// `sizeOfImage($response)`: the width and height of an image response.
fn size_of_image(response: &ImageResponse) -> Option<[u32; 2]> {
    image_size(response.content())
}

/// `listedBaseImage($product)`: the product's base image as the storefront products api lists it
/// for a guest.
async fn listed_base_image(app: &Application, product: &Product) -> Value {
    let response = Shopper::new(app)
        .get_json(route_with(
            "shop.api.products.index",
            vec![Param::Named("sort".into(), "created_at-desc".into())],
        ))
        .await;

    response.assert_ok();

    response.json()["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|listed| listed["id"] == json!(product.id))
        .map(|listed| listed["base_image"].clone())
        .unwrap_or(Value::Null)
}

/// `serveThemeFromViteDevServer($code, $server)`: serves a theme's assets from a Vite dev server,
/// which answers for any path whether or not a build has it. Dropping the directory is the
/// `afterEach` that deletes `storage_path('framework/testing/vite')`.
async fn serve_theme_from_vite_dev_server(
    app: &Application,
    code: &str,
    server: &str,
) -> laravel::Result<StorageDirectory> {
    let vite = StorageDirectory::ensure(app, "framework/testing/vite").await?;

    let hot_file = vite.join(format!("{code}.hot"));

    tokio::fs::write(&hot_file, server).await?;

    image_cache::configure(
        &format!("themes.shop.{code}.vite.hot_file"),
        json!(hot_file.to_string_lossy()),
    );

    Ok(vite)
}

struct Bench {
    disk: FakeDisk,
    product: Product,
    path: String,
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

    let product = create_simple_product(json!({})).await?;

    let path = format!("products/{}/front.png", product.id);

    disk.put(&path, fake_image("front.png", 800, 600).await?).await?;

    create!(ProductImage {
        product_id: product.id,
        r#type: "images",
        path: path.clone(),
        position: 1u32,
    })
    .await?;

    Ok(Bench { disk, product, path })
}

// ============================================================================
// Theme Templates
// ============================================================================

#[laravel::test]
async fn should_give_an_image_the_core_sizes_and_the_original_exactly_as_before_when_the_theme_lists_nothing(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_image_templates("plain", Value::Null, json!([]), json!([])).await?;

    let image = base_image_on(&channel, &bench.product).await?;

    assert_eq!(
        keys(&image),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "original_image_url",
            "alt"
        ])
    );
    assert_eq!(
        image["small_image_url"],
        json!(url(&format!("cache/small/{}", bench.path)))
    );
    assert_eq!(
        image["medium_image_url"],
        json!(url(&format!("cache/medium/{}", bench.path)))
    );
    assert_eq!(
        image["large_image_url"],
        json!(url(&format!("cache/large/{}", bench.path)))
    );
    assert_eq!(
        image["original_image_url"],
        json!(url(&format!("cache/original/{}", bench.path)))
    );

    Ok(())
}

#[laravel::test]
async fn should_give_an_image_a_url_for_a_template_the_theme_lists_for_product_images(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let image = base_image_on(&channel, &bench.product).await?;

    assert_eq!(
        keys(&image),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "product_card_image_url",
            "original_image_url",
            "alt",
        ])
    );
    assert_eq!(
        image["product_card_image_url"],
        json!(url(&format!("cache/product_card/{}", bench.path)))
    );
    assert_eq!(
        image["small_image_url"],
        json!(url(&format!("cache/small/{}", bench.path)))
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_templates_meant_for_other_images_out_of_product_images(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure("imagecache.templates.thumb", json!(WideSmall::CLASS));

    let channel = channel_running_image_templates(
        "poster",
        json!({
            "product_card": ProductCard::CLASS,
            "mobile_banner": SquareProductCard::CLASS,
        }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let image = base_image_on(&channel, &bench.product).await?;

    assert!(has_key(&image, "product_card_image_url"));
    assert!(!has_key(&image, "mobile_banner_image_url"));
    assert!(!has_key(&image, "thumb_image_url"));

    Ok(())
}

#[laravel::test]
async fn should_not_add_a_template_to_product_images_that_the_theme_registers_but_does_not_list(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!([]),
        json!([]),
    )
    .await?;

    assert!(!has_key(
        &base_image_on(&channel, &bench.product).await?,
        "product_card_image_url"
    ));
    assert!(image_cache::registry().await?.has("product_card", Some("poster")));

    Ok(())
}

#[laravel::test]
async fn should_keep_the_same_urls_when_a_theme_only_overrides_a_core_template(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "small": PosterSmall::CLASS }),
        json!(["small"]),
        json!([]),
    )
    .await?;

    assert_eq!(
        keys(&base_image_on(&channel, &bench.product).await?),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "original_image_url",
            "alt"
        ])
    );

    Ok(())
}

#[laravel::test]
async fn should_give_each_channel_the_product_images_of_the_theme_it_runs(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let poster = channel_running_image_templates(
        "poster",
        json!({ "small": PosterSmall::CLASS, "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let square = channel_running_image_templates(
        "square",
        json!({ "product_card": SquareProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let plain = channel_running_image_templates("plain", Value::Null, json!([]), json!([])).await?;

    assert!(has_key(
        &base_image_on(&poster, &bench.product).await?,
        "product_card_image_url"
    ));
    assert!(has_key(
        &base_image_on(&square, &bench.product).await?,
        "product_card_image_url"
    ));
    assert!(!has_key(
        &base_image_on(&plain, &bench.product).await?,
        "product_card_image_url"
    ));

    Ok(())
}

// ============================================================================
// Serving Images
// ============================================================================

#[laravel::test]
async fn should_serve_the_helper_urls_at_the_sizes_each_channel_theme_defines(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let poster = channel_running_image_templates(
        "poster",
        json!({ "small": PosterSmall::CLASS, "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let square = channel_running_image_templates(
        "square",
        json!({ "product_card": SquareProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let plain = channel_running_image_templates("plain", Value::Null, json!([]), json!([])).await?;

    let poster_image = base_image_on(&poster, &bench.product).await?;

    let square_image = base_image_on(&square, &bench.product).await?;

    let plain_image = base_image_on(&plain, &bench.product).await?;

    let url_of = |image: &Value, key: &str| image[key].as_str().unwrap_or_default().to_owned();

    assert_eq!(
        size_of_image(
            fetch_image_on(&app, &poster, &url_of(&poster_image, "product_card_image_url"), &[])
                .await
                .assert_ok()
        ),
        Some([240, 320])
    );
    assert_eq!(
        size_of_image(
            fetch_image_on(&app, &square, &url_of(&square_image, "product_card_image_url"), &[])
                .await
                .assert_ok()
        ),
        Some([200, 200])
    );
    assert_eq!(
        size_of_image(
            fetch_image_on(&app, &poster, &url_of(&poster_image, "small_image_url"), &[])
                .await
                .assert_ok()
        ),
        Some([300, 200])
    );
    assert_eq!(
        size_of_image(
            fetch_image_on(&app, &square, &url_of(&square_image, "medium_image_url"), &[])
                .await
                .assert_ok()
        ),
        Some([300, 300])
    );
    assert_eq!(
        size_of_image(
            fetch_image_on(&app, &plain, &url_of(&plain_image, "small_image_url"), &[])
                .await
                .assert_ok()
        ),
        Some([100, 100])
    );

    fetch_image_on(&app, &plain, &url_of(&poster_image, "product_card_image_url"), &[])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_never_reuse_one_theme_image_for_another_theme_that_defines_the_same_template_differently(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let poster = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let square = channel_running_image_templates(
        "square",
        json!({ "product_card": SquareProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let url = base_image_on(&poster, &bench.product).await?["product_card_image_url"].clone();

    assert_eq!(
        base_image_on(&square, &bench.product).await?["product_card_image_url"],
        url
    );

    let url = url.as_str().unwrap_or_default();

    let from_poster = fetch_image_on(&app, &poster, url, &[]).await;
    from_poster.assert_ok();

    let from_square = fetch_image_on(
        &app,
        &square,
        url,
        &[("If-None-Match", from_poster.header("Etag").unwrap_or_default())],
    )
    .await;
    from_square.assert_ok();

    assert_ne!(from_square.header("Etag"), from_poster.header("Etag"));
    assert_eq!(size_of_image(&from_square), Some([200, 200]));

    Ok(())
}

// ============================================================================
// Image Cache Route
// ============================================================================

#[laravel::test]
async fn should_serve_every_template_of_a_product_image_from_the_image_cache_route_the_store_configures(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure("imagecache.route", json!("img/cache"));

    image_cache::boot();

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let image = base_image_on(&channel, &bench.product).await?;

    assert_eq!(
        image["small_image_url"],
        json!(url(&format!("img/cache/small/{}", bench.path)))
    );
    assert_eq!(
        image["product_card_image_url"],
        json!(url(&format!("img/cache/product_card/{}", bench.path)))
    );
    assert_eq!(
        image["original_image_url"],
        json!(url(&format!("img/cache/original/{}", bench.path)))
    );
    assert_eq!(
        size_of_image(
            fetch_image_on(
                &app,
                &channel,
                image["product_card_image_url"].as_str().unwrap_or_default(),
                &[]
            )
            .await
            .assert_ok()
        ),
        Some([240, 320])
    );

    Ok(())
}

async fn links_every_template_to_the_stored_file(app: &Application, route: Option<&str>) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    image_cache::configure("imagecache.route", json!(route));

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let mut image = base_image_on(&channel, &bench.product).await?;
    if let Some(image) = image.as_object_mut() {
        image.remove("alt");
    }

    for key in [
        "small_image_url",
        "medium_image_url",
        "large_image_url",
        "product_card_image_url",
        "original_image_url",
    ] {
        assert!(has_key(&image, key), "the image has no [{key}]");
    }

    let stored = json!(bench.disk.url(&bench.path).await?);

    for url in image.as_object().into_iter().flat_map(serde_json::Map::values) {
        assert_eq!(*url, stored);
    }

    Ok(())
}

#[laravel::test]
async fn should_link_every_template_of_a_product_image_to_its_stored_file_when_the_image_cache_route_is_off__dataset_null(
    app: Application,
) -> laravel::Result<()> {
    links_every_template_to_the_stored_file(&app, None).await
}

#[laravel::test]
async fn should_link_every_template_of_a_product_image_to_its_stored_file_when_the_image_cache_route_is_off__dataset_empty(
    app: Application,
) -> laravel::Result<()> {
    links_every_template_to_the_stored_file(&app, Some("")).await
}

#[laravel::test]
async fn should_link_every_template_of_a_product_image_to_its_stored_file_when_the_image_cache_route_is_off__dataset_only_a_slash(
    app: Application,
) -> laravel::Result<()> {
    links_every_template_to_the_stored_file(&app, Some("/")).await
}

async fn registers_no_image_cache_route(app: &Application, route: &str) -> laravel::Result<()> {
    let _bench = before_each(app).await?;

    image_cache::configure("imagecache.route", json!(route));

    image_cache::boot();

    let category = Category::factory().has_translations().create().await?;

    let slug = CategoryTranslation::query()
        .filter(CategoryTranslation::category_id.eq(category.id))
        .first()
        .await?
        .map(|translation| translation.slug)
        .unwrap_or_default();

    app.get(format!("/outdated/{slug}"))
        .await
        .assert_redirect_to(url(&slug));

    Ok(())
}

#[laravel::test]
async fn should_register_no_image_cache_route_for_an_empty_route_leaving_every_path_to_the_storefront__dataset_empty(
    app: Application,
) -> laravel::Result<()> {
    registers_no_image_cache_route(&app, "").await
}

#[laravel::test]
async fn should_register_no_image_cache_route_for_an_empty_route_leaving_every_path_to_the_storefront__dataset_only_a_slash(
    app: Application,
) -> laravel::Result<()> {
    registers_no_image_cache_route(&app, "/").await
}

// ============================================================================
// Placeholders
// ============================================================================

#[laravel::test]
async fn should_give_a_product_without_an_image_a_placeholder_for_every_product_image_template(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    let imageless = create_simple_product(json!({})).await?;

    let image = base_image_on(&channel, &imageless).await?;

    assert_eq!(
        keys(&image),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "product_card_image_url",
            "original_image_url",
            "alt",
        ])
    );
    assert_eq!(image["product_card_image_url"], image["large_image_url"]);
    assert!(
        image["small_image_url"]
            .as_str()
            .is_some_and(|url| url.contains("small-product-placeholder"))
    );

    Ok(())
}

#[laravel::test]
async fn should_give_a_product_without_an_image_the_placeholders_its_theme_ships_in_its_own_build(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!({
            "small": "images/poster-small.webp",
            "large": "images/poster-large.webp",
            "original": "images/poster-original.webp",
        }),
    )
    .await?;

    let _vite = serve_theme_from_vite_dev_server(&app, "poster", "http://poster-vite.test").await?;

    let image = base_image_on(&channel, &create_simple_product(json!({})).await?).await?;

    assert_eq!(
        image["small_image_url"],
        json!("http://poster-vite.test/src/Resources/assets/images/poster-small.webp")
    );
    assert_eq!(
        image["large_image_url"],
        json!("http://poster-vite.test/src/Resources/assets/images/poster-large.webp")
    );
    assert_eq!(
        image["original_image_url"],
        json!("http://poster-vite.test/src/Resources/assets/images/poster-original.webp")
    );
    assert_eq!(image["product_card_image_url"], image["large_image_url"]);
    assert!(
        image["medium_image_url"]
            .as_str()
            .is_some_and(|url| url.contains("medium-product-placeholder"))
    );

    Ok(())
}

#[laravel::test]
async fn should_show_the_core_placeholder_where_the_theme_ships_one_its_build_cannot_resolve_reporting_it(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let reported = exceptions::fake();

    let channel = channel_running_image_templates(
        "broken",
        Value::Null,
        json!([]),
        json!({
            "small": "images/not-in-the-build.webp",
            "medium": 42,
        }),
    )
    .await?;

    let image = base_image_on(&channel, &create_simple_product(json!({})).await?).await?;

    assert!(
        image["small_image_url"]
            .as_str()
            .is_some_and(|url| url.contains("small-product-placeholder"))
    );
    assert!(
        image["medium_image_url"]
            .as_str()
            .is_some_and(|url| url.contains("medium-product-placeholder"))
    );

    reported.assert_reported_where(|exception: &InvalidTemplate| {
        exception.message().contains("[images/not-in-the-build.webp]")
    });

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[medium]"));

    Ok(())
}

#[laravel::test]
async fn should_give_admin_requests_the_core_placeholders_whatever_placeholders_the_channel_theme_ships(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        Value::Null,
        json!([]),
        json!({ "small": "images/poster-small.webp" }),
    )
    .await?;

    let _vite = serve_theme_from_vite_dev_server(&app, "poster", "http://poster-vite.test").await?;

    core::refresh().await?.set_current_channel(channel.id);

    core::use_request(&format!("http://poster.test/{}/sales/orders", admin_url()));

    assert!(
        product_image::get_placeholder_url("small")
            .await?
            .contains("small-product-placeholder")
    );

    Ok(())
}

#[laravel::test]
async fn should_hand_the_product_gallery_the_placeholder_the_theme_ships(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure("responsecache.enabled", json!(false));

    let theme = default_channel().await?.theme.unwrap_or_default();

    image_cache::configure(
        &format!("themes.shop.{theme}.customize.image_cache.placeholders"),
        json!({ "large": "images/gallery-placeholder.webp" }),
    );

    let _vite = serve_theme_from_vite_dev_server(&app, &theme, "http://theme-vite.test").await?;

    let url_key = bench.product.attribute_value("url_key").await?;

    app.get(route_with(
        "shop.product_or_category.index",
        vec![Param::from(url_key.as_str().unwrap_or_default())],
    ))
    .await
    .assert_ok()
    .assert_see_html("gallery-placeholder.webp")
    .assert_dont_see_html("large-product-placeholder");

    Ok(())
}

// ============================================================================
// Storefront API
// ============================================================================

#[laravel::test]
async fn should_carry_the_theme_product_images_into_the_storefront_product_api(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure(
        &format!(
            "themes.shop.{}.customize.image_cache",
            default_channel().await?.theme.unwrap_or_default()
        ),
        json!({
            "templates": { "product_card": ProductCard::CLASS },
            "product_images": ["product_card"],
        }),
    );

    let base_image = listed_base_image(&app, &bench.product).await;

    assert!(has_key(&base_image, "product_card_image_url"));
    assert!(
        base_image["product_card_image_url"]
            .as_str()
            .is_some_and(|url| url.ends_with(&format!("/cache/product_card/{}", bench.path)))
    );
    assert!(
        base_image["small_image_url"]
            .as_str()
            .is_some_and(|url| url.ends_with(&format!("/cache/small/{}", bench.path)))
    );

    Ok(())
}

#[laravel::test]
async fn should_not_serve_a_cached_product_listing_built_for_the_theme_a_channel_ran_before(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let mut channel = default_channel().await?;

    image_cache::configure(
        &format!(
            "themes.shop.{}.customize.image_cache",
            channel.theme.clone().unwrap_or_default()
        ),
        json!({
            "templates": { "product_card": ProductCard::CLASS },
            "product_images": ["product_card"],
        }),
    );

    channel_running_image_templates("plain", Value::Null, json!([]), json!([])).await?;

    assert!(has_key(
        &listed_base_image(&app, &bench.product).await,
        "product_card_image_url"
    ));

    update!(channel { theme: "plain" }).await?;

    ChannelUpdated { channel }.dispatch().await?;

    assert!(!has_key(
        &listed_base_image(&app, &bench.product).await,
        "product_card_image_url"
    ));

    Ok(())
}

// ============================================================================
// Admin Requests
// ============================================================================

#[laravel::test]
async fn should_give_admin_requests_the_core_product_images_only_whatever_theme_the_channel_runs(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let channel = channel_running_image_templates(
        "poster",
        json!({ "product_card": ProductCard::CLASS }),
        json!(["product_card"]),
        json!([]),
    )
    .await?;

    core::refresh().await?.set_current_channel(channel.id);

    core::use_request(&format!("http://poster.test/{}/sales/orders", admin_url()));

    assert_eq!(image_cache::registry().await?.current_theme(), None);
    assert_eq!(
        keys(&Value::Object(
            product_image::get_product_base_image(&fresh(&bench.product).await?).await?
        )),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "original_image_url",
            "alt"
        ])
    );

    core::use_request("http://poster.test/");

    assert_eq!(
        image_cache::registry().await?.current_theme().as_deref(),
        Some("poster")
    );

    Ok(())
}

// ============================================================================
// Invalid Templates
// ============================================================================

#[laravel::test]
async fn should_leave_out_an_unusable_template_or_a_product_image_name_that_is_not_registered(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    let channel = channel_running_image_templates(
        "broken",
        json!({
            "products/card": ProductCard::CLASS,
            "original": PosterSmall::CLASS,
            "logo": ProductCard::CLASS,
            "thumb": NotATemplate::CLASS,
            "card": ProductCard::CLASS,
        }),
        json!(["products/card", "original", "thumb", "missing", 42, "card", "card"]),
        json!([]),
    )
    .await?;

    assert_eq!(
        keys(&base_image_on(&channel, &bench.product).await?),
        Some(vec![
            "small_image_url",
            "medium_image_url",
            "large_image_url",
            "card_image_url",
            "original_image_url",
            "alt",
        ])
    );

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[missing]"));

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[thumb]"));

    Ok(())
}

// ============================================================================
// Rich Snippets
// ============================================================================

#[laravel::test]
async fn should_give_the_product_rich_snippet_the_full_size_urls_of_the_product_image_helper(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    assert_eq!(
        seo::get_product_images(&fresh(&bench.product).await?).await?,
        vec![url(&format!("cache/original/{}", bench.path))]
    );

    Ok(())
}

#[laravel::test]
async fn should_give_the_product_rich_snippet_no_images_for_a_product_without_a_stored_one(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let product = create_simple_product(json!({})).await?;

    assert_eq!(seo::get_product_images(&product).await?, Vec::<String>::new());

    Ok(())
}

// ============================================================================
// Customer Pages
// ============================================================================

#[laravel::test]
async fn should_show_a_customer_review_with_the_product_image_of_the_product_image_helper(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let customer = Customer::factory().create().await?;

    create!(ProductReview::factory() {
        product_id: bench.product.id,
        customer_id: i32::try_from(customer.id)?,
    })
    .await?;

    let shopper = Shopper::new(&app);

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with("shop.customers.account.reviews.index", vec![])))
        .await
        .assert_ok()
        .assert_see(&url(&format!("cache/medium/{}", bench.path)))
        .assert_dont_see(&format!("storage/{}", bench.path));

    Ok(())
}

#[laravel::test]
async fn should_show_the_item_of_an_rma_request_with_the_product_image_of_the_product_image_helper(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let customer = Customer::factory().create().await?;

    let order = create_order(
        json!({}),
        vec![OrderItemEntry::of(bench.product.clone())],
        Some(customer.clone()),
    )
    .await?;

    let order_item = order
        .items()
        .first()
        .await?
        .ok_or_else(|| laravel::Error::msg("The order has no items."))?;

    let rma = create!(RMA {
        order_id: order.id,
        rma_status_id: default_rma_status::PENDING,
    })
    .await?;

    let reason = create!(RMAReason {
        title: "Damaged",
        status: true,
        position: 1,
    })
    .await?;

    create!(RMAItem {
        rma_id: rma.id,
        order_item_id: order_item.id,
        rma_reason_id: reason.id,
        quantity: 1u32,
        resolution: default_rma_resolution::RETURN,
    })
    .await?;

    let shopper = Shopper::new(&app);

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with("shop.customers.account.rma.view", vec![Param::from(rma.id)])))
        .await
        .assert_ok()
        .assert_see(&url(&format!("cache/small/{}", bench.path)))
        .assert_dont_see(&format!("storage/{}", bench.path));

    Ok(())
}

/// `$this->mock(RMAHelper::class)->shouldReceive('getOrderItems')->with($orderId)->andReturn($items)`.
struct MockedRmaHelper {
    order_id: u32,
    items: Vec<Value>,
}

impl RmaHelper for MockedRmaHelper {
    fn get_order_items(&self, order_id: u32) -> Pin<Box<dyn Future<Output = laravel::Result<Vec<Value>>> + Send + '_>> {
        Box::pin(async move {
            if order_id != self.order_id {
                return Err(laravel::Error::msg(format!(
                    "No matching handler found for getOrderItems({order_id})."
                )));
            }

            Ok(self.items.clone())
        })
    }
}

#[laravel::test]
async fn should_hand_the_rma_form_each_order_item_with_the_product_image_of_the_product_image_helper(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let customer = Customer::factory().create().await?;

    let order = create_order(json!({}), vec![OrderItemEntry::default()], Some(customer.clone())).await?;

    app.swap_as(Arc::new(MockedRmaHelper {
        order_id: order.id,
        items: vec![
            json!({ "product_id": bench.product.id, "base_image": bench.path }),
            json!({ "product_id": null, "base_image": null }),
        ],
    }) as Arc<dyn RmaHelper>);

    let shopper = Shopper::new(&app);

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .get_json(route_with(
            "shop.customers.account.rma.get_order_items",
            vec![Param::from(order.id)],
        ))
        .await
        .assert_ok()
        .assert_json_path("0.base_image_url", url(&format!("cache/small/{}", bench.path)))
        .assert_json_path("1.base_image_url", Value::Null);

    Ok(())
}
