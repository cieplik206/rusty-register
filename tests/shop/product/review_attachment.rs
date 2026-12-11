//! Port of `packages/Webkul/Shop/tests/Feature/Product/ReviewAttachmentTest.php`.

use app::models::customer::Customer;
use app::models::product::{ProductReview, ProductReviewAttachment};
use app::product::product_review_attachments::{self, ReviewAttachmentFile};
use app::product::product_reviews::{self, NewReview};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::support::product::create_simple_product;
use crate::support::{form_fields, route_with, set_config};

/// `reviewForAttachments()`: a review for attachments to belong to.
async fn review_for_attachments() -> laravel::Result<ProductReview> {
    let customer = Customer::factory().create().await?;
    let product = create_simple_product(json!({})).await?;

    create!(ProductReview::factory() {
        product_id: product.id,
        customer_id: customer.id as i32,
        name: customer.first_name.clone(),
    })
    .await
}

/// `svgAttachment($name, $markup)`, handed to the repositories directly.
fn svg_attachment(name: &str, markup: &str) -> ReviewAttachmentFile {
    ReviewAttachmentFile {
        client_name: name.to_owned(),
        mime_type: "image/svg+xml".to_owned(),
        contents: markup.as_bytes().to_vec(),
    }
}

/// `svgAttachment($name, $markup)`, uploaded with a request.
fn svg_upload(name: &str, markup: &str) -> Attachment {
    Attachment::from_data(markup.to_owned(), name).mime("image/svg+xml")
}

/// `postReviewWithAttachments($productId, $attachments)`: a guest review of the product carrying
/// the attachments.
async fn post_review_with_attachments(
    app: &Application,
    product_id: u32,
    attachments: Vec<Attachment>,
) -> laravel::Result<TestResponse> {
    set_config(&[("catalog.products.review.guest_review", json!(1))]).await?;

    let mut request = app
        .post(route_with("shop.api.products.reviews.store", vec![product_id.into()]))
        .header("accept", "application/json")
        .form(form_fields(json!({
            "title": "Looks good",
            "name": "Guest",
            "comment": "Arrived quickly.",
            "rating": 5,
        })));

    for (index, attachment) in attachments.into_iter().enumerate() {
        request = request.attach(&format!("attachments[{index}]"), attachment);
    }

    Ok(request.await)
}

/// `soleAttachmentOf($productId)`: the single attachment recorded against a review of the product.
async fn sole_attachment_of(product_id: u32) -> laravel::Result<ProductReviewAttachment> {
    let review_ids: Vec<u32> = ProductReview::query()
        .filter(ProductReview::product_id.eq(product_id))
        .pluck(ProductReview::id)
        .await?;

    let mut attachments = ProductReviewAttachment::query()
        .filter(ProductReviewAttachment::review_id.is_in(review_ids))
        .get()
        .await?;

    assert_eq!(attachments.len(), 1, "expected exactly one attachment");

    Ok(attachments.remove(0))
}

/// `Storage::files($directory)`.
async fn files(disk: &FakeDisk, directory: &str) -> laravel::Result<Vec<String>> {
    disk.files(directory).try_collect().await
}

/// `ProductReviewAttachment::where('review_id', $reviewId)->count()`.
async fn attachment_count(review_id: u32) -> laravel::Result<u64> {
    ProductReviewAttachment::query()
        .filter(ProductReviewAttachment::review_id.eq(review_id))
        .count()
        .await
}

/// `ProductReview::where('product_id', $productId)->exists()`.
async fn product_has_reviews(product_id: u32) -> laravel::Result<bool> {
    ProductReview::query()
        .filter(ProductReview::product_id.eq(product_id))
        .exists()
        .await
}

// Recording A Readable Batch

#[laravel::test]
async fn should_record_every_attachment_when_all_of_them_can_be_sanitized(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    let review = review_for_attachments().await?;

    product_review_attachments::upload(
        vec![
            svg_attachment("one.svg", "<svg><rect/></svg>"),
            svg_attachment("two.svg", "<svg><circle/></svg>"),
        ],
        &review,
    )
    .await?;

    assert_eq!(attachment_count(review.id).await?, 2);
    assert_eq!(files(&disk, &format!("reviews/{}", review.id)).await?.len(), 2);
    Ok(())
}

// Refusing A Batch Holding An Unreadable File

#[laravel::test]
async fn should_record_nothing_and_leave_no_file_when_one_attachment_cannot_be_sanitized(
    _app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    let review = review_for_attachments().await?;

    let upload = product_review_attachments::upload(
        vec![
            svg_attachment("readable.svg", "<svg><rect/></svg>"),
            svg_attachment("broken.svg", "<svg><rect></svg>"),
        ],
        &review,
    )
    .await;

    let error = upload.expect_err("the upload should fail validation");
    assert!(error.is::<InvalidInput>(), "expected a validation error, got: {error}");
    assert_eq!(attachment_count(review.id).await?, 0);
    assert!(files(&disk, &format!("reviews/{}", review.id)).await?.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_leave_no_review_behind_when_an_attachment_cannot_be_sanitized(
    _app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let create = product_reviews::create_with_attachments(NewReview {
        product_id: product.id,
        customer_id: Some(customer.id),
        name: customer.first_name.clone(),
        title: "Looks good".to_owned(),
        comment: "Arrived quickly.".to_owned(),
        rating: 5,
        status: "pending".to_owned(),
        attachments: vec![svg_attachment("broken.svg", "<svg><rect></svg>")],
    })
    .await;

    let error = create.expect_err("creating the review should fail validation");
    assert!(error.is::<InvalidInput>(), "expected a validation error, got: {error}");
    assert_eq!(
        ProductReview::query()
            .filter(ProductReview::product_id.eq(product.id))
            .count()
            .await?,
        0
    );
    Ok(())
}

// Taking Attachments With A Review

#[laravel::test]
async fn should_take_an_svg_attachment_with_a_review_and_store_it_without_its_script(
    app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("public")?;

    let product = create_simple_product(json!({})).await?;

    post_review_with_attachments(
        &app,
        product.id,
        vec![svg_upload(
            "logo.svg",
            r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect/></svg>"#,
        )],
    )
    .await?
    .assert_ok();

    let attachment = sole_attachment_of(product.id).await?;

    assert_eq!(attachment.mime_type.as_deref(), Some("svg+xml"));
    let stored = disk.get(&attachment.path).await?;
    assert!(!String::from_utf8_lossy(&stored).contains("<script"));
    Ok(())
}

#[laravel::test]
async fn should_take_a_video_attachment_with_a_review(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    let product = create_simple_product(json!({})).await?;

    post_review_with_attachments(
        &app,
        product.id,
        vec![Attachment::fake("clip.mp4", 100).mime("video/mp4")],
    )
    .await?
    .assert_ok();

    assert_eq!(sole_attachment_of(product.id).await?.r#type, "video");
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_image_type_a_review_does_not_take_and_name_the_field_attachments(
    app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    let product = create_simple_product(json!({})).await?;

    post_review_with_attachments(
        &app,
        product.id,
        vec![Attachment::fake("scan.tiff", 10).mime("image/tiff")],
    )
    .await?
    .assert_unprocessable()
    .assert_invalid_messages(&[("attachments.0", "The Attachments field must be a file of type")]);

    assert!(!product_has_reviews(product.id).await?);
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_html_page_named_as_an_svg_attachment(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("public")?;

    let product = create_simple_product(json!({})).await?;

    post_review_with_attachments(
        &app,
        product.id,
        vec![svg_upload(
            "logo.svg",
            "<!doctype html><html><body><script>alert(1)</script></body></html>",
        )],
    )
    .await?
    .assert_unprocessable()
    .assert_invalid(&["attachments.0"]);

    assert!(!product_has_reviews(product.id).await?);
    Ok(())
}
