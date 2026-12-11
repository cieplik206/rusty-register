//! Port of `packages/Webkul/Admin/tests/Feature/Customers/ReviewTest.php`.

use std::path::Path;

use app::events::{ReviewDeleted, ReviewDeleting, ReviewUpdated, ReviewUpdating};
use app::models::customer::Customer;
use app::models::product::{Product, ProductReview, ProductReviewAttachment};
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use super::get_json;
use crate::support::product::create_simple_product;
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `beforeEach(fn () => Storage::fake())`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// What `createReview($withAttachment)` returns.
#[allow(dead_code)]
struct CreatedReview {
    product: Product,
    customer: Customer,
    review: ProductReview,
    attachment: Option<ProductReviewAttachment>,
}

/// `createReview($withAttachment)`: a product review with an optional attachment.
async fn create_review(with_attachment: bool) -> laravel::Result<CreatedReview> {
    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let review = create!(ProductReview::factory() {
        product_id: product.id,
        customer_id: customer.id as i32,
        name: customer.first_name.clone(),
    })
    .await?;

    let mut attachment = None;

    if with_attachment {
        let file = Attachment::fake_image("review.png", 10, 10);
        let content_type = file.content_type();
        let (file_type, mime_type) = content_type.split_once('/').unwrap_or((content_type.as_str(), ""));

        let path = format!("reviews/{}/{}.png", review.id, laravel::str::random(40));
        let contents = file.read(Path::new(".")).await.expect("the fake image reads");
        storage::put(&path, contents).await?;

        attachment = Some(
            create!(ProductReviewAttachment::factory() {
                path: path,
                review_id: review.id,
                r#type: file_type,
                mime_type: mime_type,
            })
            .await?,
        );
    }

    Ok(CreatedReview {
        product,
        customer,
        review,
        attachment,
    })
}

// Index

#[laravel::test]
async fn should_return_the_reviews_index_page(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.customers.customers.review.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.customers.reviews.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_reviews_index_page(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    app.get(route("admin.customers.customers.review.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_review_details_with_attachment(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let CreatedReview { review, attachment, .. } = create_review(true).await?;
    let attachment = attachment.expect("the review has an attachment");

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.customers.customers.review.edit",
        vec![review.id.into()],
    ))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.id", review.id)
    .assert_json_path("data.title", &review.title)
    .assert_json_path("data.comment", &review.comment);

    disk.assert_exists(&attachment.path).await;
    Ok(())
}

// Update

#[laravel::test]
async fn should_update_the_status_of_a_review(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let CreatedReview { review, .. } = create_review(false).await?;

    let admin = login_as_admin().await?;

    let status = fake(|fake| fake.pick(&["approved", "disapproved", "pending"]).to_string());

    get_json(app.put(route_with(
        "admin.customers.customers.review.update",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({ "status": status }))
    .await
    .assert_ok()
    .assert_json_path(
        "message",
        trans("admin::app.customers.reviews.index.edit.update-success", &[]),
    );

    app.assert_database_has(
        "product_reviews",
        json!({
            "id": review.id,
            "status": status,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_status_is_missing_on_update(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let CreatedReview { review, .. } = create_review(false).await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route_with(
        "admin.customers.customers.review.update",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({}))
    .await
    .assert_unprocessable()
    .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_status_is_invalid_on_update(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let CreatedReview { review, .. } = create_review(false).await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route_with(
        "admin.customers.customers.review.update",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({ "status": "invalid_status" }))
    .await
    .assert_unprocessable()
    .assert_invalid(&["status"]);
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_updating_a_review(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let events = laravel::event::fake();

    let CreatedReview { review, .. } = create_review(false).await?;

    let admin = login_as_admin().await?;

    get_json(app.put(route_with(
        "admin.customers.customers.review.update",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({ "status": "approved" }))
    .await
    .assert_ok();

    events.assert_dispatched::<ReviewUpdating>();
    events.assert_dispatched::<ReviewUpdated>();
    Ok(())
}

// Destroy

#[laravel::test]
async fn should_delete_a_review_and_its_attachments(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let CreatedReview { review, attachment, .. } = create_review(true).await?;
    let attachment = attachment.expect("the review has an attachment");

    let admin = login_as_admin().await?;

    let response = get_json(app.delete(route_with(
        "admin.customers.customers.review.delete",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.reviews.index.datagrid.delete-success", &[]),
    );

    app.assert_database_missing("product_reviews", json!({ "id": review.id }))
        .await;
    app.assert_database_missing("product_review_attachments", json!({ "id": attachment.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_dispatch_events_when_deleting_a_review(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let events = laravel::event::fake();

    let CreatedReview { review, .. } = create_review(false).await?;

    let admin = login_as_admin().await?;

    get_json(app.delete(route_with(
        "admin.customers.customers.review.delete",
        vec![review.id.into()],
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok();

    events.assert_dispatched::<ReviewDeleting>();
    events.assert_dispatched::<ReviewDeleted>();
    Ok(())
}

// Mass Delete

#[laravel::test]
async fn should_mass_delete_reviews(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;
    let customer = Customer::factory().create().await?;

    let (product_id, customer_id, name) = (product.id, customer.id as i32, customer.first_name.clone());
    let reviews = ProductReview::factory()
        .count(3)
        .sequence(move |review, _, _| {
            review
                .product_id(product_id)
                .customer_id(customer_id)
                .name(name.clone())
        })
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.review.mass_delete")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": reviews.iter().map(|review| review.id).collect::<Vec<_>>(),
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.reviews.index.datagrid.mass-delete-success", &[]),
    );

    for review in &reviews {
        app.assert_database_missing("product_reviews", json!({ "id": review.id }))
            .await;
    }
    Ok(())
}

// Mass Update

#[laravel::test]
async fn should_mass_update_review_status(app: Application) -> laravel::Result<()> {
    fake_default_disk()?;

    let product = create_simple_product(json!({})).await?;
    let customer = Customer::factory().create().await?;

    let (product_id, customer_id) = (product.id, customer.id as i32);
    let reviews = ProductReview::factory()
        .count(3)
        .sequence(move |review, _, _| review.product_id(product_id).customer_id(customer_id).status("pending"))
        .create()
        .await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.customers.customers.review.mass_update")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": reviews.iter().map(|review| review.id).collect::<Vec<_>>(),
            "value": "approved",
        }))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans("admin::app.customers.reviews.index.datagrid.mass-update-success", &[]),
    );

    for review in &reviews {
        app.assert_database_has(
            "product_reviews",
            json!({
                "id": review.id,
                "status": "approved",
            }),
        )
        .await;
    }
    Ok(())
}
