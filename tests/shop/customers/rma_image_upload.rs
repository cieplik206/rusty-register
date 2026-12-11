//! Port of `packages/Webkul/Shop/tests/Feature/Customers/RMAImageUploadTest.php`.

use app::models::customer::Customer;
use app::models::rma::{RMA, RMAImage};
use app::models::sales::Order;
use app::rma::enums::DefaultRmaStatus;
use app::rma::images::{ImageField, manage_images};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order};

const PNG: &[u8] = include_bytes!("../fixtures/image.png");

/// `returnAwaitingPhotos()`: a pending return on a fresh order, the state an upload is attached
/// to.
async fn return_awaiting_photos() -> laravel::Result<RMA> {
    let order = create_order(
        json!({ "status": Order::STATUS_PENDING }),
        vec![OrderItemEntry::default()],
        Some(Customer::factory().create().await?),
    )
    .await?;

    create!(RMA {
        order_id: order.id,
        rma_status_id: Some(DefaultRmaStatus::Pending.value()),
    })
    .await
}

/// `UploadedFile::fake()->image($name)`.
fn image(name: &str) -> ImageField {
    ImageField::Upload {
        name: name.to_owned(),
        contents: PNG.to_vec(),
    }
}

/// `uploadPhotos($rma, $files, $input)`: run the photos of a return through the repository the
/// way a multipart request does, the posted input fields ahead of the files
/// (`array_merge($input, $files)`).
async fn upload_photos(rma: &RMA, files: Vec<ImageField>, input: Vec<ImageField>) -> laravel::Result<()> {
    let mut images = input;
    images.extend(files);

    manage_images(images, rma).await
}

async fn images_of(rma: &RMA) -> laravel::Result<Vec<RMAImage>> {
    RMAImage::query()
        .filter(RMAImage::rma_id.eq(rma.id))
        .order_by(RMAImage::id)
        .get()
        .await
}

// Storing An Uploaded Photo

#[laravel::test]
async fn should_store_an_uploaded_photo_where_the_row_it_writes_points(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("private")?;

    let rma = return_awaiting_photos().await?;

    upload_photos(&rma, vec![image("damage.png")], vec![]).await?;

    let images = images_of(&rma).await?;

    assert_eq!(images.len(), 1);
    assert!(disk.exists(images[0].path.as_deref().unwrap_or_default()).await?);
    Ok(())
}

#[laravel::test]
async fn should_keep_no_row_whose_file_it_never_wrote(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("private")?;

    let rma = return_awaiting_photos().await?;

    upload_photos(&rma, vec![image("damage.png")], vec![]).await?;

    let paths: Vec<Option<String>> = RMAImage::query()
        .filter(RMAImage::rma_id.eq(rma.id))
        .pluck(RMAImage::path)
        .await?;

    for path in paths {
        assert!(disk.exists(path.as_deref().unwrap_or_default()).await?);
    }
    Ok(())
}

#[laravel::test]
async fn should_delete_the_stored_file_of_a_photo_it_replaces(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("private")?;

    let rma = return_awaiting_photos().await?;

    upload_photos(&rma, vec![image("first.png")], vec![]).await?;

    let replaced = images_of(&rma)
        .await?
        .into_iter()
        .next()
        .and_then(|image| image.path)
        .unwrap_or_default();

    upload_photos(&rma, vec![image("second.png")], vec![]).await?;

    assert!(!disk.exists(&replaced).await?);
    Ok(())
}

#[laravel::test]
async fn should_store_the_photo_when_the_form_also_posts_the_empty_field_the_picker_renders(
    _app: Application,
) -> laravel::Result<()> {
    let disk = storage::fake("private")?;

    let rma = return_awaiting_photos().await?;

    upload_photos(&rma, vec![image("damage.png")], vec![ImageField::Empty]).await?;

    let images = images_of(&rma).await?;

    assert_eq!(images.len(), 1);
    assert!(disk.exists(images[0].path.as_deref().unwrap_or_default()).await?);
    Ok(())
}
