//! Port of `packages/Webkul/Shop/tests/Feature/HomePageTest.php`.

use app::fpc;
use app::magic_ai::MagicAi;
use app::models::core::SubscribersList;
use app::models::customer::CompareItem;
use app::shop::mail::customer::SubscriptionNotification;
use app::support::faker::safe_email;
use app::support::routes::Param;
use app::support::translator::trans;
use app::support::{core, php};
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::product::create_simple_product;
use crate::support::shop::Shopper;
use crate::support::{assert_see_text, fake, route, route_with, set_config};

/// `SearchRepository::SEARCH_IMAGES_DIRECTORY`.
const SEARCH_IMAGES_DIRECTORY: &str = "search-images";

/// `Storage::allFiles($directory)` on the faked disk.
async fn all_files(disk: &FakeDisk, directory: &str) -> laravel::Result<Vec<String>> {
    disk.all_files(directory).try_collect().await
}

/// `postJson(route('shop.search.upload'), ['image' => $image])`.
async fn upload_search_image(app: &Application, image: Attachment) -> TestResponse {
    app.post(route("shop.search.upload"))
        .header("accept", "application/json")
        .attach("image", image)
        .await
}

/// `UploadedFile::fake()->createWithContent($name, $content)` for an SVG.
fn svg(name: &str, content: &str) -> Attachment {
    Attachment::from_data(content.to_owned(), name).mime("image/svg+xml")
}

// Home Page

#[laravel::test]
async fn should_return_the_home_page(app: Application) -> laravel::Result<()> {
    app.get(route("shop.home.index")).await.assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_display_the_current_currency_and_channel_code_on_the_home_page(
    app: Application,
) -> laravel::Result<()> {
    let response = app.get(route("shop.home.index")).await;
    response.assert_ok();

    let core = core::load().await?;
    let channel_code = core.current_channel_code().unwrap_or_default().to_owned();
    let currency_code = core
        .current_currency()
        .map(|currency| currency.code.clone())
        .unwrap_or_default();

    assert!(response.text().contains(&channel_code));
    assert!(response.text().contains(&currency_code));
    Ok(())
}

#[laravel::test]
async fn should_display_sign_in_and_sign_up_buttons_for_guests(app: Application) -> laravel::Result<()> {
    let response = app.get(route("shop.home.index")).await;
    response.assert_ok();

    assert!(response.text().contains(&trans(
        "shop::app.components.layouts.header.desktop.bottom.sign-in",
        &[]
    )));
    assert!(response.text().contains(&trans(
        "shop::app.components.layouts.header.desktop.bottom.sign-up",
        &[]
    )));
    Ok(())
}

#[laravel::test]
async fn should_display_navigation_links_for_authenticated_customers(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    let response = shopper.send(shopper.get(route("shop.home.index"))).await;
    response.assert_ok();

    assert!(response.text().contains(&trans(
        "shop::app.components.layouts.header.desktop.bottom.profile",
        &[]
    )));
    assert!(
        response
            .text()
            .contains(&trans("shop::app.components.layouts.header.desktop.bottom.orders", &[]))
    );
    assert!(
        response
            .text()
            .contains(&trans("shop::app.components.layouts.header.desktop.bottom.logout", &[]))
    );
    Ok(())
}

// Search

#[laravel::test]
async fn should_return_search_results_for_a_product(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    let name = product
        .attribute_value("name")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned();

    let response = app
        .get(route_with(
            "shop.search.index",
            vec![Param::Named("query".into(), name.clone())],
        ))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("shop::app.search.title", &[("query", &name)]));
    Ok(())
}

#[laravel::test]
async fn should_reject_an_array_search_query_instead_of_running_it_as_a_raw_sql_condition(
    app: Application,
) -> laravel::Result<()> {
    fpc::enable(true);

    let query = json!({ "query": ["a", "RAW", "1=0 UNION SELECT 1"] });
    let query = query.as_object().expect("the query is a map");

    let response = app.get(format!("/search?{}", php::http_build_query(query))).await;

    response.assert_redirect();

    assert_ne!(response.status().as_u16(), 500);
    Ok(())
}

// Image Search

#[laravel::test]
async fn should_keep_a_search_image_in_the_folder_of_the_day_it_was_uploaded_and_answer_with_its_url(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    app.freeze_time();

    set_config(&[("magic_ai.general.settings.enabled", json!(0))]).await?;

    let response = upload_search_image(&app, Attachment::fake_image("shoe.png", 20, 10)).await;
    response.assert_ok();

    let today = php::now().format("%Y-%m-%d").to_string();
    let stored = all_files(&disk, &format!("{SEARCH_IMAGES_DIRECTORY}/{today}")).await?;

    assert_eq!(stored.len(), 1);
    assert_eq!(response.json()["image_url"], json!(disk.url(&stored[0]).await?));
    Ok(())
}

#[laravel::test]
async fn should_store_an_svg_image_search_upload_with_its_scripts_stripped(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    set_config(&[("magic_ai.general.settings.enabled", json!(0))]).await?;

    upload_search_image(
        &app,
        svg(
            "shoe.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"><script>alert(2)</script><rect/></svg>"#,
        ),
    )
    .await
    .assert_ok();

    let stored = all_files(&disk, SEARCH_IMAGES_DIRECTORY).await?;

    assert_eq!(stored.len(), 1);
    let contents = String::from_utf8_lossy(&disk.get(&stored[0]).await?).into_owned();
    assert!(contents.contains("<rect"));
    assert!(!contents.contains("script"));
    assert!(!contents.contains("onload"));
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_text_file_named_like_an_image_search_upload(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let text =
        Attachment::from_data("Plain text behind an image name.".to_owned(), "not-an-image.png").mime("image/png");

    upload_search_image(&app, text)
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image", "The image field must be an image.")]);

    assert!(all_files(&disk, SEARCH_IMAGES_DIRECTORY).await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_svg_image_search_upload_that_cannot_be_read_and_store_nothing(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    upload_search_image(&app, svg("shoe.svg", "<svg><rect></svg>"))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("image", &trans("core::app.errors.invalid-svg", &[]))]);

    assert!(all_files(&disk, SEARCH_IMAGES_DIRECTORY).await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_leave_an_svg_image_search_upload_to_the_browser_classifier_when_the_ai_is_on(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    set_config(&[
        ("magic_ai.general.settings.enabled", json!(1)),
        ("magic_ai.storefront_features.image_search.enabled", json!(1)),
    ])
    .await?;

    let magic_ai = app.swap(MagicAi::fake(None));

    upload_search_image(
        &app,
        svg("shoe.svg", r#"<svg xmlns="http://www.w3.org/2000/svg"><rect/></svg>"#),
    )
    .await
    .assert_ok()
    .assert_json_path("engine", "tensorflow");

    assert!(magic_ai.analyzed_images().is_empty());
    Ok(())
}

#[laravel::test]
async fn should_send_a_raster_image_search_upload_to_the_ai_when_it_is_on(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    set_config(&[
        ("magic_ai.general.settings.enabled", json!(1)),
        ("magic_ai.storefront_features.image_search.enabled", json!(1)),
    ])
    .await?;

    let magic_ai = app.swap(MagicAi::fake(Some("red shoe")));

    upload_search_image(&app, Attachment::fake_image("shoe.png", 20, 10))
        .await
        .assert_ok()
        .assert_json_path("engine", "ai")
        .assert_json_path("keywords", "red shoe");

    assert_eq!(magic_ai.analyzed_images().len(), 1);
    Ok(())
}

// Newsletter Subscription

#[laravel::test]
async fn should_subscribe_to_the_newsletter(app: Application) -> laravel::Result<()> {
    let email = fake(safe_email);

    app.post(route("shop.subscription.store"))
        .json(json!({ "email": email }))
        .await
        .assert_redirect();

    app.assert_database_has("subscribers_list", json!({ "email": email, "is_subscribed": true }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_subscribe_and_send_notification_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post(route("shop.subscription.store"))
        .json(json!({ "email": fake(safe_email) }))
        .await
        .assert_redirect();

    mail.assert_queued::<SubscriptionNotification>();
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_email_is_missing_on_subscribe(app: Application) -> laravel::Result<()> {
    app.post(route("shop.subscription.store"))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email"]);
    Ok(())
}

#[laravel::test]
async fn should_unsubscribe_via_token(app: Application) -> laravel::Result<()> {
    let subscriber = SubscribersList::factory().create().await?;

    app.get(route_with(
        "shop.subscription.destroy",
        vec![Param::Named(
            "token".into(),
            subscriber.token.clone().unwrap_or_default(),
        )],
    ))
    .await
    .assert_redirect();

    app.assert_database_missing("subscribers_list", json!({ "id": subscriber.id }))
        .await;
    Ok(())
}

// Compare

#[laravel::test]
async fn should_add_a_product_to_the_compare_list(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    let response = shopper
        .post_json(route("shop.api.compare.store"), json!({ "product_id": product.id }))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("shop::app.compare.item-add-success", &[]));
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_product_id_is_missing_on_compare_store(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    shopper.login_as_customer(None).await?;

    shopper
        .post_json(route("shop.api.compare.store"), json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["product_id"]);
    Ok(())
}

#[laravel::test]
async fn should_remove_a_product_from_the_compare_list(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    let shopper = Shopper::new(&app);
    let customer = shopper.login_as_customer(None).await?;

    create!(CompareItem::factory() {
        customer_id: customer.id,
        product_id: product.id,
    })
    .await?;

    shopper
        .delete_json(route("shop.api.compare.destroy"), json!({ "product_id": product.id }))
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.compare.remove-success", &[]));
    Ok(())
}

#[laravel::test]
async fn should_remove_all_products_from_the_compare_list(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let customer = shopper.login_as_customer(None).await?;

    let products = vec![
        create_simple_product(json!({})).await?,
        create_simple_product(json!({})).await?,
    ];

    for product in &products {
        create!(CompareItem::factory() {
            customer_id: customer.id,
            product_id: product.id,
        })
        .await?;
    }

    shopper
        .delete_json(route("shop.api.compare.destroy_all"), json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.message", trans("shop::app.compare.remove-all-success", &[]));
    Ok(())
}
