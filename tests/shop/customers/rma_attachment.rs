//! Port of `packages/Webkul/Shop/tests/Feature/Customers/RMAAttachmentTest.php`.

use app::models::customer::Customer;
use app::models::rma::{RMA, RMAImage, RMAMessage};
use app::models::sales::Order;
use app::rma::enums::DefaultRmaStatus;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order};
use crate::support::shop::Shopper;
use crate::support::{fake, json_values, route, route_with, set_config};

/// `messageWithAttachment($customer, $disk)`: a conversation message carrying an attachment on a
/// return the given customer owns. PHP defaults the disk to `private`.
async fn message_with_attachment(customer: &Customer, disk: &str) -> laravel::Result<RMAMessage> {
    let order = create_order(
        json!({ "status": Order::STATUS_PENDING }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;

    let rma = create!(RMA {
        order_id: order.id,
        rma_status_id: Some(DefaultRmaStatus::Pending.value()),
    })
    .await?;

    let mut message = create!(RMAMessage {
        rma_id: rma.id,
        message: "Here is the damage.",
        attachment: Some("damage.png".to_owned()),
    })
    .await?;

    let path = format!(
        "rmas/{}/conversations/{}/{}.png",
        rma.id,
        message.id,
        fake(|fake| fake.alphanumeric(40))
    );

    storage::disk(disk)?.put(&path, "attachment contents").await?;

    message
        .update_values(json_values(&json!({ "attachment_path": path })))
        .await?;

    Ok(message)
}

/// `imageOnReturn($customer)`: a photo on a return the given customer owns, stored the way an
/// upload stores it.
async fn image_on_return(customer: &Customer) -> laravel::Result<RMAImage> {
    let order = create_order(
        json!({ "status": Order::STATUS_PENDING }),
        vec![OrderItemEntry::default()],
        Some(customer.clone()),
    )
    .await?;

    let rma = create!(RMA {
        order_id: order.id,
        rma_status_id: Some(DefaultRmaStatus::Pending.value()),
    })
    .await?;

    let path = format!("rmas/{}/images/{}.png", rma.id, fake(|fake| fake.alphanumeric(40)));

    storage::disk("private")?.put(&path, "photo contents").await?;

    create!(RMAImage {
        rma_id: rma.id,
        path: Some(path),
    })
    .await
}

// Attachment Access

#[laravel::test]
async fn should_give_a_customer_the_attachment_of_their_own_return(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let message = message_with_attachment(&customer, "private").await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.rma.attachment",
            vec![message.id.into()],
        )))
        .await
        .assert_ok()
        .assert_download("damage.png");
    Ok(())
}

#[laravel::test]
async fn should_not_give_a_customer_the_attachment_of_another_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let message = message_with_attachment(&Customer::factory().create().await?, "private").await?;

    shopper
        .login_as_customer(Some(Customer::factory().create().await?))
        .await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.rma.attachment",
            vec![message.id.into()],
        )))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn should_send_a_guest_to_the_login_page_rather_than_an_attachment(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let message = message_with_attachment(&Customer::factory().create().await?, "private").await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.rma.attachment",
            vec![message.id.into()],
        )))
        .await
        .assert_redirect_to(route("shop.customer.session.index"));
    Ok(())
}

#[laravel::test]
async fn should_still_serve_an_attachment_stored_before_attachments_moved_off_the_public_disk(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let message = message_with_attachment(&customer, &app.config().filesystems.default).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with(
            "shop.customers.account.rma.attachment",
            vec![message.id.into()],
        )))
        .await
        .assert_ok()
        .assert_download("damage.png");
    Ok(())
}

// Return Photos

#[laravel::test]
async fn should_show_a_customer_a_photo_on_their_own_return(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = Customer::factory().create().await?;

    let image = image_on_return(&customer).await?;

    shopper.login_as_customer(Some(customer)).await?;

    shopper
        .send(shopper.get(route_with("shop.customers.account.rma.image", vec![image.id.into()])))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test]
async fn should_not_show_a_customer_a_photo_on_another_return(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let image = image_on_return(&Customer::factory().create().await?).await?;

    shopper
        .login_as_customer(Some(Customer::factory().create().await?))
        .await?;

    shopper
        .send(shopper.get(route_with("shop.customers.account.rma.image", vec![image.id.into()])))
        .await
        .assert_not_found();
    Ok(())
}

// Uploads

#[laravel::test]
async fn should_name_a_return_photo_by_its_label_when_the_file_is_not_of_an_allowed_type(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[(
        "sales.rma.setting.allowed_file_extension",
        json!("image/jpeg,image/png"),
    )])
    .await?;

    shopper.login_as_customer(None).await?;

    // `UploadedFile::fake()->create('photo.txt', 1, 'text/plain')`: a kilobyte of text.
    let upload = Attachment::from_data(vec![b'a'; 1024], "photo.txt").mime("text/plain");

    shopper
        .send(
            shopper
                .post(route("shop.customers.account.rma.store"))
                .header("accept", "application/json")
                .attach("images[0]", upload),
        )
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("images.0", "The Images field")]);
    Ok(())
}

#[laravel::test]
async fn should_refuse_a_return_photo_of_text_whatever_type_its_name_and_the_browser_claim(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[(
        "sales.rma.setting.allowed_file_extension",
        json!("image/jpeg,image/png"),
    )])
    .await?;

    shopper.login_as_customer(None).await?;

    let upload =
        Attachment::from_data("Plain text behind an image name.".to_owned(), "not-an-image.png").mime("image/png");

    shopper
        .send(
            shopper
                .post(route("shop.customers.account.rma.store"))
                .header("accept", "application/json")
                .attach("images[0]", upload),
        )
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("images.0", "The Images field must be a file of type")]);
    Ok(())
}
