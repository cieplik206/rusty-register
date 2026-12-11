//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/DownloadableTest.php`.

use app::models::product::{Product, ProductDownloadableSample, ProductFlat};
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::storage::{self, FakeDisk};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{float, text};
use crate::support::product::{create_downloadable_product, store_and_update_downloadable_product};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// The `beforeEach`: `Storage::fake('public')` and `Storage::fake('private')`.
fn fake_disks() -> laravel::Result<(FakeDisk, FakeDisk)> {
    Ok((storage::fake("public")?, storage::fake("private")?))
}

// Store

#[laravel::test]
async fn should_store_a_downloadable_product_and_redirect_to_edit(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let admin = login_as_admin().await?;

    let sku = fake(|fake| fake.uuid().to_string());

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "downloadable",
            "attribute_family_id": 1,
            "sku": sku,
        }))
        .await
        .assert_ok()
        .assert_json_structure(json!({ "data": ["redirect_url"] }));

    let product = Product::query().filter(Product::sku.eq(&sku)).first().await?;

    let product = product.expect("the product is stored");
    assert_eq!(product.r#type, "downloadable");
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_downloadable_product(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let admin = login_as_admin().await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.edit.title", &[]));
    assert_see_text(&response, &text(&product.attribute_value("name").await?));
    Ok(())
}

// Product Flat — Via Real Store + Update Flow

#[laravel::test]
async fn should_populate_product_flat_after_store_and_update(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    let flat = flat.expect("the product_flat row exists");
    assert_eq!(flat.sku, product.sku);
    assert_eq!(flat.r#type.as_deref(), Some("downloadable"));
    assert_eq!(flat.name.as_deref(), Some("Test Downloadable Product"));
    assert_eq!(float(flat.price.as_ref()), 49.99);
    assert!(flat.weight.is_none());
    assert_eq!(flat.status, Some(true));
    assert_eq!(flat.visible_individually, Some(true));
    Ok(())
}

// Downloadable Links and Samples — Via Real Store + Update Flow

#[laravel::test]
async fn should_create_downloadable_links_after_store_and_update(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let mut product = store_and_update_downloadable_product(&app, json!({})).await?;

    product.load(Product::downloadable_links).await?;

    assert_eq!(product.downloadable_links.len(), 2);

    let link_one = product
        .downloadable_links
        .iter()
        .find(|link| link.sort_order == Some(0));

    let link_one = link_one.expect("the link sorted first exists");
    assert_eq!(link_one.url.as_deref(), Some("https://example.com/file1.pdf"));
    assert_eq!(float(Some(&link_one.price)), 10.0);
    assert_eq!(link_one.downloads, 5);
    assert_eq!(link_one.r#type, "url");
    Ok(())
}

#[laravel::test]
async fn should_create_downloadable_samples_after_store_and_update(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    let samples = ProductDownloadableSample::query()
        .filter(ProductDownloadableSample::product_id.eq(product.id))
        .get()
        .await?;

    assert_eq!(samples.len(), 1);

    let sample = &samples[0];

    assert_eq!(sample.url.as_deref(), Some("https://example.com/sample.pdf"));
    assert_eq!(sample.r#type, "url");
    Ok(())
}

#[laravel::test]
async fn should_not_create_inventory_for_a_downloadable_product(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    app.assert_database_missing("product_inventories", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

// File Upload

#[laravel::test]
async fn should_upload_a_downloadable_link_file(app: Application) -> laravel::Result<()> {
    let (_public, private) = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    // `postJson` with an `UploadedFile` sends the file as a multipart upload.
    let response = app
        .post(route_with(
            "admin.catalog.products.upload_link",
            vec![product.id.into()],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", Attachment::fake("document.pdf", 100))
        .await;

    response.assert_ok().assert_json_path("file_name", "document.pdf");

    let file = response.json()["file"].as_str().unwrap_or_default().to_owned();

    if private.exists(&file).await? {
        private.delete(&file).await?;
    }
    Ok(())
}

#[laravel::test]
async fn should_upload_a_downloadable_sample_file(app: Application) -> laravel::Result<()> {
    let (public, _private) = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    // `postJson` with an `UploadedFile` sends the file as a multipart upload.
    let response = app
        .post(route_with(
            "admin.catalog.products.upload_sample",
            vec![product.id.into()],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach("file", Attachment::fake("sample.pdf", 100))
        .await;

    response.assert_ok().assert_json_path("file_name", "sample.pdf");

    let file = response.json()["file"].as_str().unwrap_or_default().to_owned();

    if public.exists(&file).await? {
        public.delete(&file).await?;
    }
    Ok(())
}

// Update Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_downloadable_product_update(
    app: Application,
) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let admin = login_as_admin().await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sku", "url_key", "name", "price", "short_description", "description"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_downloadable_product_and_clean_up_all_related_tables(app: Application) -> laravel::Result<()> {
    let _disks = fake_disks()?;

    let product = store_and_update_downloadable_product(&app, json!({})).await?;

    let admin = login_as_admin().await?;

    let product_id = product.id;

    app.delete(route_with("admin.catalog.products.delete", vec![product_id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("admin::app.catalog.products.delete-success", &[]));

    app.assert_database_missing("products", json!({ "id": product_id }))
        .await;

    app.assert_database_missing("product_flat", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_attribute_values", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_downloadable_links", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_downloadable_samples", json!({ "product_id": product_id }))
        .await;
    Ok(())
}
