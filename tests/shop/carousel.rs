//! Port of `packages/Webkul/Shop/tests/Feature/CarouselTest.php`.

// Dataset rows are named `case__dataset_row`, as the coverage map reads them.
#![allow(non_snake_case)]

use app::support::views::render_component;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `Blade::render('<x-shop::carousel :options="$options" />', ['options' => ['images' => $images]])`.
fn carousel(images: Value) -> laravel::Result<String> {
    render_component("shop::carousel", json!({ "options": { "images": images } }))
}

/// `Storage::url($path)` on Bagisto's default disk, `public`.
async fn storage_url(path: &str) -> laravel::Result<String> {
    storage::disk("public")?.url(path).await
}

/// `e(json_encode($value), false)`: PHP's JSON encoding of a string, slashes escaped, then
/// HTML-escaped without encoding an entity twice.
fn escaped_json(value: &str) -> String {
    let encoded = serde_json::to_string(value)
        .expect("a string encodes")
        .replace('/', "\\/");

    encoded
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn assert_contains(html: &str, needle: &str) {
    assert!(html.contains(needle), "expected [{needle}] in the HTML:\n{html}");
}

fn assert_not_contains(html: &str, needle: &str) {
    assert!(!html.contains(needle), "expected no [{needle}] in the HTML:\n{html}");
}

/// The test application with its default disk on a bucket served from a CDN
/// rather than the local disk: `Storage::shouldReceive('getAdapter')` and `Storage::shouldReceive('url')`.
fn app_with_storage_on_a_cdn() -> Application {
    app::testing::configure()
        .with_env("FILESYSTEM_DISK", "cdn")
        .with_env(
            "LARAVEL_CLOUD_DISK_CONFIG",
            json!([{
                // The installer seeds its public disk locally; URL resolution uses the default CDN disk.
                "disk": "cdn",
                "bucket": "bagisto",
                "endpoint": "https://bucket.example.com",
                "access_key_id": "key",
                "access_key_secret": "secret",
                "url": "https://cdn.example.com",
                "is_default": true,
            }])
            .to_string(),
        )
        .create()
}

// Slides

#[laravel::test]
async fn should_server_render_the_first_carousel_image_so_the_lcp_image_is_discoverable(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero banner", "link": "" },
    ]))?;

    assert_contains(&html, "fetchpriority=\"high\"");
    assert_contains(
        &html,
        &format!("src=\"{}\"", storage_url("themes/default/sections/1/hero.webp").await?),
    );
    assert_contains(&html, "cache/medium/themes/default/sections/1/hero.webp");
    assert_contains(&html, "alt=\"Hero banner\"");
    assert_not_contains(&html, "loading=\"lazy\"");
    Ok(())
}

#[laravel::test]
async fn should_resolve_a_stored_carousel_path_against_the_disk_rather_than_assuming_a_storage_url(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": "" },
    ]))?;

    assert_contains(&html, &storage_url("themes/default/sections/1/hero.webp").await?);
    assert_not_contains(&html, "src=\"themes/default/sections/1/hero.webp\"");
    Ok(())
}

#[laravel::test]
async fn should_still_render_a_path_recorded_with_the_old_storage_prefix(_app: Application) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "storage/themes/default/sections/1/hero.webp", "title": "Hero", "link": "" },
    ]))?;

    assert_contains(&html, &storage_url("themes/default/sections/1/hero.webp").await?);
    assert_contains(&html, "cache/medium/themes/default/sections/1/hero.webp");
    assert_not_contains(&html, "cache/medium/storage/");
    Ok(())
}

#[laravel::test]
async fn should_skip_a_carousel_entry_that_records_no_image(_app: Application) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "", "title": "Empty", "link": "" },
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": "" },
    ]))?;

    assert_contains(&html, "alt=\"Hero\"");
    assert_not_contains(&html, "alt=\"Empty\"");
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_a_shimmer_placeholder_when_the_carousel_has_no_images(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([]))?;

    assert_contains(&html, "shimmer");
    assert_not_contains(&html, "fetchpriority=\"high\"");
    Ok(())
}

// Slide Links

#[laravel::test]
async fn should_resolve_a_slide_link_recorded_as_a_path_against_the_site_serving_the_request(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": "formal-wear-female" },
    ]))?;

    assert_contains(&html, &escaped_json(&laravel::url::to("formal-wear-female")));
    assert_not_contains(&html, "&quot;link&quot;:&quot;formal-wear-female&quot;");
    Ok(())
}

#[laravel::test]
async fn should_leave_a_slide_link_to_somewhere_else_exactly_as_it_was_entered(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": "https://facebook.com/bagisto" },
    ]))?;

    assert_contains(&html, &escaped_json("https://facebook.com/bagisto"));
    Ok(())
}

async fn should_leave_a_slide_with_no_link_unclickable(link: &str) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": link },
    ]))?;

    assert_contains(&html, "&quot;link&quot;:null");
    assert_not_contains(&html, &format!("{},", escaped_json(&laravel::url::to("/"))));
    Ok(())
}

#[laravel::test]
async fn should_leave_a_slide_with_no_link_unclickable__dataset_empty(_app: Application) -> laravel::Result<()> {
    should_leave_a_slide_with_no_link_unclickable("").await
}

#[laravel::test]
async fn should_leave_a_slide_with_no_link_unclickable__dataset_whitespace(_app: Application) -> laravel::Result<()> {
    should_leave_a_slide_with_no_link_unclickable("   ").await
}

// Image Sizes

#[laravel::test]
async fn should_size_every_slide_through_the_image_cache_templates_rather_than_rewriting_its_path(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "storage/themes/default/sections/1/storage-hero.webp", "title": "Hero", "link": "" },
    ]))?;

    let original = storage_url("themes/default/sections/1/storage-hero.webp").await?;

    assert_contains(
        &html,
        &format!(
            "srcset=\"{original} 1920w, {} 1280w, {} 1024w, {} 768w\"",
            laravel::url::to("cache/large/themes/default/sections/1/storage-hero.webp"),
            laravel::url::to("cache/medium/themes/default/sections/1/storage-hero.webp"),
            laravel::url::to("cache/small/themes/default/sections/1/storage-hero.webp"),
        ),
    );
    Ok(())
}

#[laravel::test(app = app_with_storage_on_a_cdn)]
async fn should_serve_the_original_slide_from_a_disk_that_is_not_local_and_its_sizes_through_the_image_cache(
    _app: Application,
) -> laravel::Result<()> {
    let html = carousel(json!([
        { "image": "themes/default/sections/1/hero.webp", "title": "Hero", "link": "" },
    ]))?;

    assert_contains(
        &html,
        "src=\"https://cdn.example.com/themes/default/sections/1/hero.webp\"",
    );
    assert_contains(
        &html,
        &laravel::url::to("cache/large/themes/default/sections/1/hero.webp"),
    );
    assert_not_contains(&html, "https://cdn.example.com/cache/");
    Ok(())
}
