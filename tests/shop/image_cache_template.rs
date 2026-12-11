//! Port of `packages/Webkul/Shop/tests/Feature/ImageCacheTemplateTest.php`.

#![allow(non_snake_case, reason = "dataset tests keep Pest's `__` before the dataset name")]

use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use app::image_cache::{
    self, BindingResolution, InvalidTemplate, Large, Medium, PRODUCT_IMAGES, Small, Template, TemplateRegistry,
    TemplateValue, Templates, UnprocessableImage, UnprocessableImageContext,
};
use app::models::core::Channel;
use app::support::exceptions;
use app::support::php;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::fixtures::image_cache::{
    self as fixtures, AbortingFilter, CountingTemplateRegistry, FailingFilter, HiddenFilter, InjectedFilter,
    NotATemplate, PosterSmall, ProductCard, RespondingFilter, SizedFilter, WideSmall,
};
use crate::fixtures::images::{
    ImageResponse, StorageDirectory, fake_image, get_image, has_key, image_size, pairs, rawurlencode, url,
};
use crate::support::merge;

/// `themeWithImageTemplates($code, $templates)`: a storefront theme with the given image templates,
/// served by a channel on its own host.
async fn theme_with_image_templates(code: &str, templates: Value) -> laravel::Result<Channel> {
    image_cache::configure(
        &format!("themes.shop.{code}"),
        merge(
            image_cache::configured("themes.shop.default"),
            json!({
                "name": php::ucfirst(code),
                "customize": { "image_cache": { "templates": templates } },
            }),
        ),
    );

    create!(Channel::factory() {
        theme: code,
        hostname: format!("http://{code}.test"),
    })
    .await
}

/// `imageOn($host, $template, $path, $headers)`: requests an image template on a host. PHP clears
/// the resolved core first; each request here resolves the host's channel afresh.
async fn image_on(
    app: &Application,
    host: &str,
    template: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> ImageResponse {
    let (name, theme) = template
        .split_once('@')
        .unwrap_or((template, host.trim_end_matches(".test")));
    if !image_cache::RESERVED.contains(&name.to_lowercase().as_str()) {
        // Preparation is the write-side operation under test; the HTTP assertion reads its result.
        let _ = image_cache::controller::prepare_template(path, name, Some(theme)).await;
    }
    get_image(app, &format!("http://{host}/cache/{template}/{path}"), headers).await
}

/// `dimensionsOf($response)`: the width and height of an image response.
fn dimensions_of(response: &ImageResponse) -> Option<[u32; 2]> {
    image_size(response.content())
}

/// The registry's templates as configuration lists them: `toBe(config('imagecache.templates'))`.
fn templates_of(config: &Value) -> Option<Templates> {
    config
        .as_object()?
        .iter()
        .map(|(name, class)| Some((name.clone(), class.as_str()?.to_owned())))
        .collect()
}

/// The names of a template set, in order (`array_keys`).
fn names(templates: &Templates) -> Vec<&str> {
    templates.iter().map(|(name, _)| name.as_str()).collect()
}

/// `count($array)`.
fn count(array: &Value) -> usize {
    array.as_object().map_or(0, serde_json::Map::len)
}

struct Bench {
    files: StorageDirectory,
    source: String,
}

/// `beforeEach`. Dropping the bench's files is the `afterEach` that deletes them.
async fn before_each(app: &Application) -> laravel::Result<Bench> {
    fixtures::register();

    image_cache::configure(
        "imagecache.templates",
        json!({
            "small": Small::CLASS,
            "medium": Medium::CLASS,
            "large": Large::CLASS,
        }),
    );

    let source = "imagecache-templates/source.png".to_owned();

    let files = StorageDirectory::ensure(app, "app/public/imagecache-templates").await?;

    tokio::fs::write(files.join("source.png"), fake_image("source.png", 800, 600).await?).await?;

    Ok(Bench { files, source })
}

// ============================================================================
// Template Registry
// ============================================================================

#[laravel::test]
async fn should_resolve_the_core_templates_for_a_theme_that_registers_none(app: Application) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    theme_with_image_templates("plain", Value::Null).await?;

    let registry = image_cache::registry().await?;

    let configured = templates_of(&image_cache::configured("imagecache.templates"));

    assert_eq!(registry.theme(Some("plain")), Templates::new());
    assert_eq!(Some(registry.all(Some("plain"))), configured);
    assert_eq!(Some(registry.all(Some("default"))), configured);
    assert_eq!(Some(registry.all(None)), configured);

    Ok(())
}

#[laravel::test]
async fn should_let_a_theme_override_a_core_template_and_inherit_the_rest(app: Application) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    let registry = image_cache::registry().await?;

    assert_eq!(
        registry.find("small", Some("poster")).as_deref(),
        Some(PosterSmall::CLASS)
    );
    assert_eq!(registry.find("medium", Some("poster")).as_deref(), Some(Medium::CLASS));
    assert_eq!(registry.find("large", Some("poster")).as_deref(), Some(Large::CLASS));
    assert_eq!(
        image_cache::configured("imagecache.templates.small"),
        json!(Small::CLASS)
    );

    Ok(())
}

#[laravel::test]
async fn should_let_a_theme_add_a_template_of_its_own_without_touching_the_core_ones(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "product_card": ProductCard::CLASS })).await?;

    let registry = image_cache::registry().await?;

    assert!(registry.has("product_card", Some("poster")));
    assert!(!registry.has("product_card", Some("default")));
    assert_eq!(
        names(&registry.all(Some("poster"))),
        ["small", "medium", "large", "product_card"]
    );
    assert!(!has_key(
        &image_cache::configured("imagecache.templates"),
        "product_card"
    ));

    Ok(())
}

#[laravel::test]
async fn should_share_one_template_registry_across_a_request(app: Application) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let first = image_cache::registry().await?;

    let second = image_cache::registry().await?;

    assert!(std::ptr::addr_eq(Arc::as_ptr(&first), Arc::as_ptr(&second)));

    Ok(())
}

#[laravel::test]
async fn should_check_each_template_only_once_however_many_image_urls_a_page_builds(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    // `app()->scoped(TemplateRegistry::class, CountingTemplateRegistry::class)`.
    let counting = Arc::new(CountingTemplateRegistry::default());

    app.swap_as(Arc::clone(&counting) as Arc<dyn TemplateRegistry>);

    let registry = image_cache::registry().await?;

    for _url in 1..=3 {
        registry.find("small", None);
    }

    assert_eq!(
        counting.checks.load(Ordering::SeqCst),
        count(&image_cache::configured("imagecache.templates"))
    );

    Ok(())
}

#[laravel::test]
async fn should_keep_a_template_registry_subclass_bound_before_the_image_cache_registers(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    // `app()->bind(TemplateRegistry::class, CountingTemplateRegistry::class)`.
    app.swap_as(Arc::new(CountingTemplateRegistry::default()) as Arc<dyn TemplateRegistry>);

    image_cache::register();

    let resolved: Arc<dyn Any + Send + Sync> = image_cache::registry().await?;

    assert!(resolved.downcast::<CountingTemplateRegistry>().is_ok());

    Ok(())
}

#[laravel::test]
async fn should_check_the_core_templates_again_once_their_configuration_changes(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let registry = image_cache::registry().await?;

    assert_eq!(registry.find("small", None).as_deref(), Some(Small::CLASS));

    image_cache::configure("imagecache.templates.small", json!(WideSmall::CLASS));

    assert_eq!(registry.find("small", None).as_deref(), Some(WideSmall::CLASS));

    Ok(())
}

#[laravel::test]
async fn should_check_the_templates_of_a_theme_again_once_they_change(app: Application) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    let registry = image_cache::registry().await?;

    assert_eq!(
        registry.find("small", Some("poster")).as_deref(),
        Some(PosterSmall::CLASS)
    );

    image_cache::configure(
        "themes.shop.poster.customize.image_cache.templates.small",
        json!(WideSmall::CLASS),
    );

    assert_eq!(
        registry.find("small", Some("poster")).as_deref(),
        Some(WideSmall::CLASS)
    );

    Ok(())
}

#[laravel::test]
async fn should_resolve_the_same_template_name_to_each_theme_own_class(app: Application) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    theme_with_image_templates("wide", json!({ "small": WideSmall::CLASS })).await?;

    let registry = image_cache::registry().await?;

    assert_eq!(
        registry.find("small", Some("poster")).as_deref(),
        Some(PosterSmall::CLASS)
    );
    assert_eq!(registry.find("small", Some("wide")).as_deref(), Some(WideSmall::CLASS));
    assert_eq!(registry.find("small", Some("default")).as_deref(), Some(Small::CLASS));

    Ok(())
}

// ============================================================================
// Serving Images
// ============================================================================

#[laravel::test]
async fn should_serve_each_channel_the_dimensions_its_theme_defines_for_the_same_image(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates(
        "poster",
        json!({ "small": PosterSmall::CLASS, "product_card": ProductCard::CLASS }),
    )
    .await?;

    theme_with_image_templates("wide", json!({ "small": WideSmall::CLASS })).await?;

    theme_with_image_templates("plain", Value::Null).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "poster.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([300, 200])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "wide.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([400, 100])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "plain.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([100, 100])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "poster.test", "product_card", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([240, 320])
    );

    image_on(&app, "wide.test", "product_card", &bench.source, &[])
        .await
        .assert_not_found();

    image_on(&app, "plain.test", "product_card", &bench.source, &[])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_core_template_for_a_name_the_theme_does_not_register(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "poster.test", "medium", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([300, 300])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "poster.test", "large", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([600, 600])
    );

    Ok(())
}

#[laravel::test]
async fn should_serve_a_core_size_the_configuration_leaves_out_with_the_package_template_of_that_name(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure("imagecache.templates", json!({ "small": WideSmall::CLASS }));

    theme_with_image_templates("plain", Value::Null).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "plain.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([400, 100])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "plain.test", "medium", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([300, 300])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "plain.test", "large", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([600, 600])
    );

    Ok(())
}

#[laravel::test]
async fn should_never_hand_one_theme_the_image_another_theme_produced_under_the_same_name(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    theme_with_image_templates("wide", json!({ "small": WideSmall::CLASS })).await?;

    let poster = image_on(&app, "poster.test", "small", &bench.source, &[]).await;
    poster.assert_ok();

    let wide = image_on(&app, "wide.test", "small", &bench.source, &[]).await;
    wide.assert_ok();

    assert_ne!(poster.content(), wide.content());
    assert_ne!(poster.header("Etag"), wide.header("Etag"));

    let poster_etag = poster.header("Etag").unwrap_or_default();

    image_on(
        &app,
        "poster.test",
        "small",
        &bench.source,
        &[("If-None-Match", poster_etag)],
    )
    .await
    .assert_status(304);

    let revalidated = image_on(
        &app,
        "wide.test",
        "small",
        &bench.source,
        &[("If-None-Match", poster_etag)],
    )
    .await;
    revalidated.assert_ok();

    assert_eq!(dimensions_of(&revalidated), Some([400, 100]));

    Ok(())
}

async fn only_resolves_registered_templates(app: &Application, template: &str) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    image_on(app, "poster.test", template, &bench.source, &[])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_only_resolve_a_requested_name_against_the_registered_templates__dataset_unregistered_name(
    app: Application,
) -> laravel::Result<()> {
    only_resolves_registered_templates(&app, "thumbnail").await
}

#[laravel::test]
async fn should_only_resolve_a_requested_name_against_the_registered_templates__dataset_core_class_name(
    app: Application,
) -> laravel::Result<()> {
    only_resolves_registered_templates(&app, &rawurlencode(Large::CLASS)).await
}

#[laravel::test]
async fn should_only_resolve_a_requested_name_against_the_registered_templates__dataset_theme_class_name(
    app: Application,
) -> laravel::Result<()> {
    only_resolves_registered_templates(&app, &rawurlencode(PosterSmall::CLASS)).await
}

#[laravel::test]
async fn should_only_resolve_a_requested_name_against_the_registered_templates__dataset_php_class(
    app: Application,
) -> laravel::Result<()> {
    only_resolves_registered_templates(&app, "stdClass").await
}

// ============================================================================
// Invalid Templates
// ============================================================================

#[laravel::test]
async fn should_skip_and_report_an_invalid_theme_template_keeping_the_core_template_of_that_name(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates(
        "broken",
        json!({
            "small": NotATemplate::CLASS,
            "hidden": HiddenFilter::CLASS,
            "missing": "Webkul\\Missing\\ImageTemplate",
            "numeric": 42,
            "card": ProductCard::CLASS,
        }),
    )
    .await?;

    assert_eq!(
        image_cache::registry().await?.theme(Some("broken")),
        vec![("card".to_owned(), ProductCard::CLASS.to_owned())]
    );

    reported.assert_reported::<InvalidTemplate>();

    assert_eq!(
        dimensions_of(
            image_on(&app, "broken.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([100, 100])
    );

    image_on(&app, "broken.test", "hidden", &bench.source, &[])
        .await
        .assert_not_found();

    image_on(&app, "broken.test", "missing", &bench.source, &[])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_report_each_invalid_theme_template_once_however_many_images_ask_for_it(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates(
        "broken",
        json!({
            "small": NotATemplate::CLASS,
            "missing": "Webkul\\Missing\\ImageTemplate",
        }),
    )
    .await?;

    for name in ["first", "second", "third"] {
        tokio::fs::copy(bench.files.join("source.png"), bench.files.join(format!("{name}.png"))).await?;

        image_on(
            &app,
            "broken.test",
            "small",
            &format!("imagecache-templates/{name}.png"),
            &[],
        )
        .await
        .assert_ok();
    }

    assert_eq!(reported.reported(|_: &InvalidTemplate| ()).len(), 2);

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[small]"));

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[missing]"));

    Ok(())
}

async fn reports_an_unusable_core_template(app: &Application, template: TemplateValue) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    let reported = exceptions::fake();

    image_cache::configure("imagecache.templates.small", template);

    theme_with_image_templates("plain", Value::Null).await?;

    assert_eq!(
        image_cache::registry().await?.find("small", Some("plain")).as_deref(),
        Some(Small::CLASS)
    );
    assert_eq!(
        dimensions_of(
            image_on(app, "plain.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([100, 100])
    );

    reported.assert_reported_where(|exception: &InvalidTemplate| {
        exception.message().contains("[small] of config/imagecache.php")
    });

    Ok(())
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__data_b1c91533(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Class("Webkul\\Missing\\ImageTemplate".to_owned())).await
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__data_aea27df1(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Closure(Arc::new(|image| Ok(image.cover(10, 10))))).await
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__data_a68415d4(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Class(NotATemplate::CLASS.to_owned())).await
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__data_c254f005(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Class(HiddenFilter::CLASS.to_owned())).await
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__data_4b43414e(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Object(Arc::new(ProductCard))).await
}

#[laravel::test]
async fn should_report_a_core_template_that_cannot_be_applied_and_serve_the_package_template_of_that_name_instead__dataset_number(
    app: Application,
) -> laravel::Result<()> {
    reports_an_unusable_core_template(&app, TemplateValue::Other(json!(42))).await
}

#[laravel::test]
async fn should_answer_a_core_template_under_a_name_the_package_does_not_ship_as_not_found_when_it_cannot_be_applied_reporting_it(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    image_cache::configure("imagecache.templates.thumb", json!(NotATemplate::CLASS));

    theme_with_image_templates("plain", Value::Null).await?;

    image_on(&app, "plain.test", "thumb", &bench.source, &[])
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &InvalidTemplate| {
        exception.message().contains("[thumb] of config/imagecache.php")
    });

    Ok(())
}

#[laravel::test]
async fn should_report_each_invalid_core_template_once_however_many_images_ask_for_it(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    image_cache::configure("imagecache.templates.small", json!("Webkul\\Missing\\ImageTemplate"));

    theme_with_image_templates("plain", Value::Null).await?;

    for name in ["first", "second", "third"] {
        tokio::fs::copy(bench.files.join("source.png"), bench.files.join(format!("{name}.png"))).await?;

        image_on(
            &app,
            "plain.test",
            "small",
            &format!("imagecache-templates/{name}.png"),
            &[],
        )
        .await
        .assert_ok();
    }

    assert_eq!(reported.reported(|_: &InvalidTemplate| ()).len(), 1);

    Ok(())
}

// ============================================================================
// Failing Templates
// ============================================================================

#[laravel::test]
async fn should_answer_an_image_whose_template_filter_fails_as_not_found_and_report_the_failure(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates("failing", json!({ "small": FailingFilter::CLASS })).await?;

    image_on(&app, "failing.test", "small", &bench.source, &[])
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnprocessableImage| exception.previous().is::<fixtures::Error>());

    let message = format!(
        "Image [{}] could not be processed through template [small]: The filter could not run.",
        bench.source
    );

    reported.assert_reported_where(|exception: &UnprocessableImage| exception.message() == message);

    let context = UnprocessableImageContext {
        template: "small".to_owned(),
        filename: bench.source.clone(),
        theme: Some("failing".to_owned()),
        mime: "image/png".to_owned(),
    };

    reported.assert_reported_where(|exception: &UnprocessableImage| *exception.context() == context);

    Ok(())
}

async fn answers_an_aborting_filter_as_not_found(app: &Application, filter: &str) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates("aborting", json!({ "small": filter })).await?;

    image_on(app, "aborting.test", "small", &bench.source, &[])
        .await
        .assert_not_found();

    reported.assert_nothing_reported();

    Ok(())
}

#[laravel::test]
async fn should_answer_an_image_whose_template_filter_aborts_as_not_found_reporting_nothing__dataset_abort_with_a_status(
    app: Application,
) -> laravel::Result<()> {
    answers_an_aborting_filter_as_not_found(&app, AbortingFilter::CLASS).await
}

#[laravel::test]
async fn should_answer_an_image_whose_template_filter_aborts_as_not_found_reporting_nothing__dataset_abort_with_a_response(
    app: Application,
) -> laravel::Result<()> {
    answers_an_aborting_filter_as_not_found(&app, RespondingFilter::CLASS).await
}

// ============================================================================
// Building Templates
// ============================================================================

#[laravel::test]
async fn should_build_a_template_filter_through_the_container_injecting_what_its_constructor_asks_for(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("injected", json!({ "small": InjectedFilter::CLASS })).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "injected.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([200, 200])
    );

    Ok(())
}

#[laravel::test]
async fn should_let_a_container_binding_replace_the_class_of_a_core_template(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::bind(Small::CLASS, WideSmall::CLASS);

    theme_with_image_templates("plain", Value::Null).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "plain.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([400, 100])
    );

    Ok(())
}

#[laravel::test]
async fn should_report_a_template_filter_whose_constructor_the_container_cannot_satisfy_naming_what_it_asks_for(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates("sized", json!({ "small": SizedFilter::CLASS })).await?;

    image_on(&app, "sized.test", "small", &bench.source, &[])
        .await
        .assert_not_found();

    reported.assert_reported_where(|exception: &UnprocessableImage| exception.previous().is::<BindingResolution>());

    reported.assert_reported_where(|exception: &UnprocessableImage| exception.message().contains("int $size"));

    Ok(())
}

// ============================================================================
// Reserved Names
// ============================================================================

#[laravel::test]
async fn should_not_let_a_theme_take_over_a_reserved_image_route_name(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "original": PosterSmall::CLASS })).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "poster.test", "original", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([800, 600])
    );

    Ok(())
}

#[laravel::test]
async fn should_refuse_a_reserved_image_route_name_in_any_letter_case_which_the_route_could_never_reach(
    app: Application,
) -> laravel::Result<()> {
    let _bench = before_each(&app).await?;

    let reported = exceptions::fake();

    theme_with_image_templates(
        "poster",
        json!({
            "Original": PosterSmall::CLASS,
            "LOGO": PosterSmall::CLASS,
            "poster_small": PosterSmall::CLASS,
        }),
    )
    .await?;

    assert_eq!(
        names(&image_cache::registry().await?.theme(Some("poster"))),
        ["poster_small"]
    );

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[Original]"));

    reported.assert_reported_where(|exception: &InvalidTemplate| exception.message().contains("[LOGO]"));

    Ok(())
}

// ============================================================================
// Uninstalled Themes
// ============================================================================

#[laravel::test]
async fn should_use_the_default_storefront_theme_templates_for_a_channel_whose_theme_is_not_installed(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    image_cache::configure(
        &format!(
            "themes.shop.{}.customize.image_cache.templates",
            image_cache::configured("themes.shop-default")
                .as_str()
                .unwrap_or_default()
        ),
        json!({ "small": WideSmall::CLASS }),
    );

    create!(Channel::factory() {
        theme: "uninstalled",
        hostname: "http://uninstalled.test",
    })
    .await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "uninstalled.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([400, 100])
    );

    Ok(())
}

// ============================================================================
// Pinned Themes
// ============================================================================

#[laravel::test]
async fn should_list_the_pinned_theme_templates_and_name_that_theme_in_every_image_url_but_the_original(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "product_card": ProductCard::CLASS })).await?;

    image_cache::configure(
        "themes.shop.poster.customize.image_cache.product_images",
        json!(["product_card"]),
    );

    image_cache::pin_theme(Some("poster"));

    let source = &bench.source;

    assert_eq!(
        pairs(&Value::Object(
            image_cache::image_urls(source, Some(PRODUCT_IMAGES)).await?
        )),
        pairs(&json!({
            "small_image_url": url(&format!("cache/small@poster/{source}")),
            "medium_image_url": url(&format!("cache/medium@poster/{source}")),
            "large_image_url": url(&format!("cache/large@poster/{source}")),
            "product_card_image_url": url(&format!("cache/product_card@poster/{source}")),
            "original_image_url": url(&format!("cache/original/{source}")),
        }))
    );

    Ok(())
}

async fn leaves_image_urls_bare(app: &Application, pinned: Option<&str>) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    theme_with_image_templates("poster", Value::Null).await?;

    image_cache::pin_theme(pinned);

    let source = &bench.source;

    assert_eq!(
        pairs(&Value::Object(image_cache::image_urls(source, None).await?)),
        pairs(&json!({
            "small_image_url": url(&format!("cache/small/{source}")),
            "medium_image_url": url(&format!("cache/medium/{source}")),
            "large_image_url": url(&format!("cache/large/{source}")),
            "original_image_url": url(&format!("cache/original/{source}")),
        }))
    );

    Ok(())
}

#[laravel::test]
async fn should_leave_image_urls_bare_when_no_installed_theme_is_pinned__dataset_nothing_pinned(
    app: Application,
) -> laravel::Result<()> {
    leaves_image_urls_bare(&app, None).await
}

#[laravel::test]
async fn should_leave_image_urls_bare_when_no_installed_theme_is_pinned__dataset_uninstalled_theme(
    app: Application,
) -> laravel::Result<()> {
    leaves_image_urls_bare(&app, Some("uninstalled")).await
}

#[laravel::test]
async fn should_leave_image_urls_bare_when_no_installed_theme_is_pinned__dataset_theme_configuration_path(
    app: Application,
) -> laravel::Result<()> {
    leaves_image_urls_bare(&app, Some("poster.customize")).await
}

// ============================================================================
// Theme Qualified Templates
// ============================================================================

#[laravel::test]
async fn should_cut_an_image_as_the_theme_its_url_names_whatever_theme_the_host_channel_runs(
    app: Application,
) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates(
        "poster",
        json!({ "small": PosterSmall::CLASS, "product_card": ProductCard::CLASS }),
    )
    .await?;

    theme_with_image_templates("wide", json!({ "small": WideSmall::CLASS })).await?;

    assert_eq!(
        dimensions_of(
            image_on(&app, "wide.test", "small@poster", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([300, 200])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "wide.test", "medium@poster", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([300, 300])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "wide.test", "product_card@poster", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([240, 320])
    );
    assert_eq!(
        dimensions_of(
            image_on(&app, "wide.test", "small", &bench.source, &[])
                .await
                .assert_ok()
        ),
        Some([400, 100])
    );

    Ok(())
}

#[laravel::test]
async fn should_serve_a_url_that_names_its_theme_the_same_image_on_every_host(app: Application) -> laravel::Result<()> {
    let bench = before_each(&app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    theme_with_image_templates("wide", json!({ "small": WideSmall::CLASS })).await?;

    let on_poster = image_on(&app, "poster.test", "small@poster", &bench.source, &[]).await;
    on_poster.assert_ok();

    let on_wide = image_on(&app, "wide.test", "small@poster", &bench.source, &[]).await;
    on_wide.assert_ok();

    let unqualified = image_on(&app, "wide.test", "small", &bench.source, &[]).await;

    assert_eq!(on_wide.header("Etag"), on_poster.header("Etag"));
    assert_ne!(on_wide.header("Etag"), unqualified.header("Etag"));

    Ok(())
}

async fn answers_an_unresolvable_theme_as_not_found(app: &Application, template: &str) -> laravel::Result<()> {
    let bench = before_each(app).await?;

    theme_with_image_templates("poster", json!({ "small": PosterSmall::CLASS })).await?;

    image_on(app, "poster.test", template, &bench.source, &[])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_uninstalled_theme(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "small@uninstalled").await
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_theme_conf_073de08d(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "small@poster.customize").await
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_no_theme(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "small@").await
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_no_template(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "@poster").await
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_original_w_7c777ca9(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "original@poster").await
}

#[laravel::test]
async fn should_answer_a_url_naming_no_installed_theme_or_a_reserved_name_with_a_theme_as_not_found__dataset_download_w_fc84c25a(
    app: Application,
) -> laravel::Result<()> {
    answers_an_unresolvable_theme_as_not_found(&app, "download@poster").await
}
