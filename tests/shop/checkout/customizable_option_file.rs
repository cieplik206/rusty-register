//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CustomizableOptionFileTest.php`.
//!
//! `UploadedFile::fake()->image(...)->get()` becomes a 10x10 image fixture of the same format.

use app::models::product::{
    Product, ProductCustomizableOption, ProductCustomizableOptionPrice, ProductCustomizableOptionTranslation,
};
use app::models::sales::{Order, OrderItem};
use app::sales::order_items::manage_customizable_options;
use app::support::translator::{self, trans};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{all_files, fake_default_disk, first_order_item, id_at};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::{create_simple_product, decimal};
use crate::support::shop::{Shopper, data_get};
use crate::support::{form_fields, route};

const JPEG: &[u8] = include_bytes!("../fixtures/image.jpg");

const PNG: &[u8] = include_bytes!("../fixtures/image.png");

/// `productWithFileOption($supportedExtensions)`: a simple product carrying one optional file
/// option that accepts the extensions.
async fn product_with_file_option(supported_extensions: &str) -> laravel::Result<(Product, ProductCustomizableOption)> {
    let product = create_simple_product(json!({})).await?;

    let option = create!(ProductCustomizableOption {
        product_id: product.id,
        r#type: "file",
        is_required: false,
        sort_order: 1,
        supported_file_extensions: Some(supported_extensions.to_owned()),
    })
    .await?;

    create!(ProductCustomizableOptionTranslation {
        product_customizable_option_id: option.id,
        locale: translator::locale(),
        label: Some("Artwork".to_owned()),
    })
    .await?;

    create!(ProductCustomizableOptionPrice {
        product_customizable_option_id: option.id,
        label: Some("Artwork".to_owned()),
        price: decimal(0.0),
        sort_order: 1,
    })
    .await?;

    Ok((product, option))
}

/// `orderWithUploadedOptionFile($path)`: an order whose item carries a file option pointing at
/// the path on the disk.
async fn order_with_uploaded_option_file(path: &str) -> laravel::Result<(Order, OrderItem)> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({
                "additional": {
                    "formatted_customizable_options": [
                        {
                            "id": 1,
                            "type": "file",
                            "label": { "en": "Upload File" },
                            "prices": [
                                { "label": path },
                            ],
                        },
                    ],
                },
            }),
        )],
        None,
    )
    .await?;

    let order_item = first_order_item(&order).await?;

    Ok((order, order_item))
}

/// `uploadedFileWithContents($name, $contents)`.
fn uploaded_file_with_contents(name: &str, contents: &[u8]) -> Attachment {
    Attachment::from_data(contents.to_vec(), name)
}

/// `addToCartWithUpload($product, $option, $upload, $extra)`: the product added to the cart with
/// an upload for its file option.
async fn add_to_cart_with_upload(
    shopper: &Shopper,
    product: &Product,
    option: &ProductCustomizableOption,
    upload: Attachment,
    extra: Value,
) -> TestResponse {
    let mut fields = json!({ "product_id": product.id, "quantity": 1 });
    if let (Value::Object(fields), Value::Object(extra)) = (&mut fields, extra) {
        fields.extend(extra);
    }

    shopper
        .send(
            shopper
                .post(route("shop.api.checkout.cart.store"))
                .header("accept", "application/json")
                .form(form_fields(fields))
                .attach(&format!("customizable_options[{}][0]", option.id), upload),
        )
        .await
}

fn first_price_label(order_item: &OrderItem) -> Value {
    data_get(
        order_item.additional.as_ref().unwrap_or(&Value::Null),
        "formatted_customizable_options.0.prices.0.label",
    )
}

// Order Files

#[laravel::test]
async fn should_not_relocate_a_file_outside_the_customer_upload_directory_when_managing_customizable_options(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk(&app)?;

    disk.put("products/1/victim.png", "victim-contents").await?;

    let (order, order_item) = order_with_uploaded_option_file("products/1/victim.png").await?;

    manage_customizable_options(&order_item).await?;

    disk.assert_exists("products/1/victim.png").await;

    disk.assert_missing(&format!("orders/{}/victim.png", order.id)).await;

    let order_item = order_item
        .fresh()
        .await?
        .ok_or_else(|| laravel::Error::msg("The order item is gone."))?;
    assert_eq!(first_price_label(&order_item), json!("products/1/victim.png"));
    Ok(())
}

#[laravel::test]
async fn should_relocate_a_genuinely_uploaded_customizable_option_file_into_the_orders_directory(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk(&app)?;

    disk.put("carts/42/upload.png", "upload-contents").await?;

    let (order, order_item) = order_with_uploaded_option_file("carts/42/upload.png").await?;

    manage_customizable_options(&order_item).await?;

    disk.assert_missing("carts/42/upload.png").await;

    disk.assert_exists(&format!("orders/{}/upload.png", order.id)).await;

    let order_item = order_item
        .fresh()
        .await?
        .ok_or_else(|| laravel::Error::msg("The order item is gone."))?;
    assert_eq!(
        first_price_label(&order_item),
        json!(format!("orders/{}/upload.png", order.id))
    );
    Ok(())
}

// Cart Uploads

#[laravel::test]
async fn should_store_a_customer_upload_under_its_accepted_extension(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let disk = fake_default_disk(&app)?;

    let (product, option) = product_with_file_option("jpg,png").await?;

    let upload = uploaded_file_with_contents("artwork.jpg", JPEG);

    let response = add_to_cart_with_upload(&shopper, &product, &option, upload, json!({})).await;
    response.assert_ok();
    let cart_id = id_at(&response, "data.id");

    let files = all_files(&disk, &format!("carts/{cart_id}")).await?;

    assert_eq!(files.len(), 1);
    assert!(files[0].ends_with(".jpg"));
    Ok(())
}

/// `it('should refuse a customer upload whose extension would be served as a page, even when the
/// option lists it')`, for one row of its dataset.
async fn refuses_a_page_extension(app: &Application, name: &str) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let disk = fake_default_disk(app)?;

    let (product, option) = product_with_file_option("html,svg,jpg").await?;

    add_to_cart_with_upload(
        &shopper,
        &product,
        &option,
        uploaded_file_with_contents(name, b"<script>alert(1)</script>"),
        json!({}),
    )
    .await
    .assert_bad_request()
    .assert_json_path(
        "message",
        trans("product::app.checkout.cart.invalid-file-extension", &[]),
    );

    assert!(all_files(&disk, "carts").await?.is_empty());
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_whose_extension_would_be_served_as_a_page_even_when_the_option_lists_it__dataset_html(
    app: Application,
) -> laravel::Result<()> {
    refuses_a_page_extension(&app, "payload.html").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_whose_extension_would_be_served_as_a_page_even_when_the_option_lists_it__dataset_svg(
    app: Application,
) -> laravel::Result<()> {
    refuses_a_page_extension(&app, "payload.svg").await
}

/// `it('should refuse a customer upload whose contents would be rendered as a page, whatever its
/// extension')`, for one row of its dataset.
async fn refuses_page_contents(app: &Application, name: &str, contents: &str) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let disk = fake_default_disk(app)?;

    let (product, option) = product_with_file_option("jpg,png,txt").await?;

    add_to_cart_with_upload(
        &shopper,
        &product,
        &option,
        uploaded_file_with_contents(name, contents.as_bytes()),
        json!({}),
    )
    .await
    .assert_bad_request()
    .assert_json_path(
        "message",
        trans("product::app.checkout.cart.invalid-file-extension", &[]),
    );

    assert!(all_files(&disk, "carts").await?.is_empty());
    Ok(())
}

/// Dataset row "markup named as a photo".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_whose_contents_would_be_rendered_as_a_page_whatever_its_extension__dataset_mar_8a32fac2(
    app: Application,
) -> laravel::Result<()> {
    refuses_page_contents(&app, "payload.jpg", "<!DOCTYPE html><html><body>hello</body></html>").await
}

/// Dataset row "vector image named as a picture".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_whose_contents_would_be_rendered_as_a_page_whatever_its_extension__dataset_vec_65b5319f(
    app: Application,
) -> laravel::Result<()> {
    refuses_page_contents(&app, "payload.png", r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#).await
}

/// Dataset row "xml named as text".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_whose_contents_would_be_rendered_as_a_page_whatever_its_extension__dataset_xml_192f6cb8(
    app: Application,
) -> laravel::Result<()> {
    refuses_page_contents(&app, "payload.txt", r#"<?xml version="1.0"?><root/>"#).await
}

/// `it('should refuse a customer upload with an active or missing extension when the option lists
/// none')`, for one row of its dataset.
async fn refuses_an_active_or_missing_extension(app: &Application, name: &str) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let disk = fake_default_disk(app)?;

    let (product, option) = product_with_file_option("").await?;

    add_to_cart_with_upload(
        &shopper,
        &product,
        &option,
        uploaded_file_with_contents(name, b"<script>alert(1)</script>"),
        json!({}),
    )
    .await
    .assert_bad_request();

    assert!(all_files(&disk, "carts").await?.is_empty());
    Ok(())
}

/// Dataset row "a script extension".
#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_with_an_active_or_missing_extension_when_the_option_lists_none__dataset_a_scri_a4828e08(
    app: Application,
) -> laravel::Result<()> {
    refuses_an_active_or_missing_extension(&app, "payload.php").await
}

#[allow(non_snake_case)]
#[laravel::test]
async fn should_refuse_a_customer_upload_with_an_active_or_missing_extension_when_the_option_lists_none__dataset_no_extension(
    app: Application,
) -> laravel::Result<()> {
    refuses_an_active_or_missing_extension(&app, "payload").await
}

#[laravel::test]
async fn should_store_a_customer_upload_in_the_cart_it_was_added_to_whatever_cart_id_the_request_carries(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let disk = fake_default_disk(&app)?;

    let (product, option) = product_with_file_option("png").await?;

    let upload = uploaded_file_with_contents("artwork.png", PNG);

    let response =
        add_to_cart_with_upload(&shopper, &product, &option, upload, json!({ "cart_id": "elsewhere" })).await;
    response.assert_ok();
    let cart_id = id_at(&response, "data.id");

    assert!(all_files(&disk, "carts/elsewhere").await?.is_empty());
    assert_eq!(all_files(&disk, &format!("carts/{cart_id}")).await?.len(), 1);
    Ok(())
}
