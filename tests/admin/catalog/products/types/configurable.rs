//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/ConfigurableTest.php`.

use app::models::attribute::{Attribute, AttributeFamily, AttributeOption};
use app::models::product::{Product, ProductFlat, ProductImage};
use app::support::translator::{self, trans};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage::{self, FakeDisk};
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

use super::{attribute_values, float};
use crate::support::product::{
    create_configurable_product, default_channel, default_channel_code, store_and_update_configurable_product,
};
use crate::support::{admin_session, assert_see_text, fake, form_fields, login_as_admin, route, route_with};

/// A configurable attribute looked up by its code rather than by a seeded id.
async fn configurable_attribute(code: &str) -> laravel::Result<Attribute> {
    Attribute::query()
        .filter(Attribute::code.eq(code))
        .first_or_fail()
        .await
}

/// `$product->variants`.
async fn variants(product: &Product) -> laravel::Result<Vec<Product>> {
    product.variants().get().await
}

/// `Storage::fake()`: the default disk, faked.
fn fake_default_disk() -> laravel::Result<FakeDisk> {
    storage::fake(&laravel::config().filesystems.default)
}

/// `configurablePayloadWithVariantImages($product, $files)`: the payload that updates a
/// configurable product, sending the given files as its first variant's images.
async fn configurable_payload_with_variant_images(product: &Product, files: Value) -> laravel::Result<Value> {
    let variants = variants(product).await?;

    let mut variants_data = Map::new();

    for variant in &variants {
        let name = match variant.attribute_value("name").await? {
            Value::Null => json!("Variant"),
            name => name,
        };

        variants_data.insert(
            variant.id.to_string(),
            json!({
                "sku": variant.sku,
                "name": name,
                "price": 50,
                "weight": 2,
                "status": 1,
                "inventories": { "1": 50 },
            }),
        );
    }

    let first = variants.first().expect("the product has variants").id.to_string();
    variants_data[&first]["images"] = json!({ "files": files });

    Ok(json!({
        "sku": product.sku,
        "url_key": product.attribute_value("url_key").await?,
        "name": product.attribute_value("name").await?,
        "short_description": product.attribute_value("short_description").await?,
        "description": product.attribute_value("description").await?,
        "channel": default_channel_code().await?,
        "locale": translator::locale(),
        "status": 1,
        "visible_individually": 1,
        "guest_checkout": 1,
        "variants": variants_data,
    }))
}

// Store

#[laravel::test]
async fn should_return_configurable_attributes_when_storing_without_super_attributes(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let attributes = AttributeFamily::query()
        .find_or_fail(1)
        .await?
        .configurable_attributes()
        .await?;

    let response = app
        .post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "configurable",
            "attribute_family_id": 1,
            "sku": fake(|fake| fake.uuid().to_string()),
        }))
        .await;

    response.assert_ok();

    for (key, attribute) in attributes.iter().enumerate() {
        response
            .assert_json_path(&format!("data.attributes.{key}.id"), attribute.id)
            .assert_json_path(&format!("data.attributes.{key}.code"), attribute.code.clone());

        let options = attribute.options().get().await?;

        for (option_key, option) in options.iter().enumerate() {
            response
                .assert_json_path(&format!("data.attributes.{key}.options.{option_key}.id"), option.id)
                .assert_json_path(
                    &format!("data.attributes.{key}.options.{option_key}.name"),
                    option.admin_name.clone(),
                );
        }
    }
    Ok(())
}

#[laravel::test]
async fn should_create_a_configurable_product_with_variants_when_super_attributes_are_provided(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let color = configurable_attribute("color").await?;
    let size = configurable_attribute("size").await?;

    let sku = fake(|fake| fake.uuid().to_string());

    let color_options = color.options().limit(2).pluck(AttributeOption::id).await?;
    let size_options = size.options().limit(2).pluck(AttributeOption::id).await?;

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "configurable",
            "attribute_family_id": 1,
            "sku": sku,
            "super_attributes": {
                "color": color_options,
                "size": size_options,
            },
        }))
        .await
        .assert_ok();

    let product = Product::query().filter(Product::sku.eq(&sku)).first().await?;

    let product = product.expect("the product is stored");
    assert_eq!(product.r#type, "configurable");

    let variants = variants(&product).await?;
    assert_eq!(variants.len(), 4);

    app.assert_database_has(
        "product_super_attributes",
        json!({
            "product_id": product.id,
            "attribute_id": color.id,
        }),
    )
    .await;

    app.assert_database_has(
        "product_super_attributes",
        json!({
            "product_id": product.id,
            "attribute_id": size.id,
        }),
    )
    .await;

    for variant in &variants {
        assert_eq!(variant.r#type, "simple");
        assert_eq!(variant.parent_id, Some(product.id));
    }
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_configurable_product(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_configurable_product(&[100.0, 200.0]).await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.edit.title", &[]));
    response
        .assert_see(&product.sku)
        .assert_see(&product.variants.first().expect("the product has variants").sku);
    Ok(())
}

// Product Flat — Via Real Store + Update Flow

#[laravel::test]
async fn should_populate_parent_product_flat_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    let flat = flat.expect("the product_flat row exists");
    assert_eq!(flat.sku, product.sku);
    assert_eq!(flat.r#type.as_deref(), Some("configurable"));
    assert_eq!(flat.attribute_family_id, Some(1));
    assert_eq!(flat.name.as_deref(), Some("Test Configurable Product"));
    assert_eq!(
        flat.short_description.as_deref(),
        Some("A short description for the configurable product.")
    );
    assert_eq!(
        flat.description.as_deref(),
        Some("A full description for the configurable product.")
    );
    assert!(flat.url_key.as_deref().is_some_and(|url_key| !url_key.is_empty()));
    assert!(flat.price.is_none());
    assert!(flat.weight.is_none());
    assert_eq!(flat.status, Some(true));
    assert_eq!(flat.visible_individually, Some(true));
    assert_eq!(flat.locale, Some(translator::locale()));
    assert_eq!(flat.channel, Some(default_channel_code().await?));
    Ok(())
}

#[laravel::test]
async fn should_populate_variant_product_flat_entries_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    for variant in variants(&product).await? {
        let flat = ProductFlat::query()
            .filter(ProductFlat::product_id.eq(variant.id))
            .first()
            .await?;

        let flat = flat.unwrap_or_else(|| panic!("product_flat for variant {} should exist.", variant.id));
        assert_eq!(flat.r#type.as_deref(), Some("simple"));
        assert_eq!(flat.sku, variant.sku);
        assert!(flat.name.as_deref().is_some_and(|name| !name.is_empty()));
        assert!(float(flat.price.as_ref()) > 0.0);
        assert!(float(flat.weight.as_ref()) > 0.0);
        assert_eq!(variant.parent_id, Some(product.id));
    }
    Ok(())
}

// Variant Attribute Values

#[laravel::test]
async fn should_store_super_attribute_values_on_each_variant(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    let color_id = configurable_attribute("color").await?.id;
    let size_id = configurable_attribute("size").await?.id;

    for variant in variants(&product).await? {
        let values = attribute_values(&variant).await?;

        let color_attr = values.iter().find(|value| value.attribute_id == color_id);

        let size_attr = values.iter().find(|value| value.attribute_id == size_id);

        let color_attr =
            color_attr.unwrap_or_else(|| panic!("Variant {} should have a color attribute value.", variant.id));
        assert!(color_attr.integer_value.is_some());

        let size_attr =
            size_attr.unwrap_or_else(|| panic!("Variant {} should have a size attribute value.", variant.id));
        assert!(size_attr.integer_value.is_some());
    }
    Ok(())
}

// Inventory — Variant Level

#[laravel::test]
async fn should_create_inventory_for_each_variant_after_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    for variant in variants(&product).await? {
        app.assert_database_has(
            "product_inventories",
            json!({
                "product_id": variant.id,
                "inventory_source_id": 1,
            }),
        )
        .await;
    }

    app.assert_database_missing("product_inventories", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

// Channel Assignment

#[laravel::test]
async fn should_assign_the_configurable_product_and_variants_to_the_current_channel(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    let channel_id = default_channel().await?.id;

    app.assert_database_has(
        "product_channels",
        json!({
            "product_id": product.id,
            "channel_id": channel_id,
        }),
    )
    .await;

    for variant in variants(&product).await? {
        app.assert_database_has(
            "product_channels",
            json!({
                "product_id": variant.id,
                "channel_id": channel_id,
            }),
        )
        .await;
    }
    Ok(())
}

// Update — Change Variant Values and Verify

#[laravel::test]
async fn should_update_variant_values_and_reflect_changes_in_product_flat(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    let all_variants = variants(&product).await?;

    let variant = all_variants.first().expect("the product has variants");

    let mut variants_data = Map::new();

    variants_data.insert(
        variant.id.to_string(),
        json!({
            "sku": variant.sku,
            "name": "Updated Variant Name",
            "price": 79.99,
            "weight": 3,
            "status": 1,
            "inventories": { "1": 250 },
        }),
    );

    for other_variant in all_variants.iter().skip(1) {
        let name = match other_variant.attribute_value("name").await? {
            Value::Null => json!("Variant"),
            name => name,
        };

        variants_data.insert(
            other_variant.id.to_string(),
            json!({
                "sku": other_variant.sku,
                "name": name,
                "price": 50,
                "weight": 2,
                "status": 1,
                "inventories": { "1": 50 },
            }),
        );
    }

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.attribute_value("url_key").await?,
            "name": product.attribute_value("name").await?,
            "short_description": product.attribute_value("short_description").await?,
            "description": product.attribute_value("description").await?,
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
            "status": 1,
            "visible_individually": 1,
            "guest_checkout": 1,
            "variants": variants_data,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(variant.id))
        .first()
        .await?
        .expect("the variant's product_flat row exists");

    assert_eq!(flat.name.as_deref(), Some("Updated Variant Name"));
    assert_eq!(float(flat.price.as_ref()), 79.99);
    assert_eq!(float(flat.weight.as_ref()), 3.0);
    Ok(())
}

// Variant Images

// `Storage::fake()` runs before the bench here, not after it as in PHP: the framework fakes a
// disk only before any disk is resolved. The bench uploads nothing, so the disk starts as empty.

#[laravel::test]
async fn should_reject_a_file_on_a_variant_that_is_not_an_image_and_store_nothing(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = store_and_update_configurable_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    let variant = variants(&product)
        .await?
        .into_iter()
        .next()
        .expect("the product has variants");

    let payload = configurable_payload_with_variant_images(&product, json!({})).await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            &format!("variants[{}][images][files][0]", variant.id),
            // `UploadedFile::fake()->create('document.pdf', 10, 'application/pdf')`.
            Attachment::fake("document.pdf", 10).mime("application/pdf"),
        )
        .form(form_fields(payload))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            format!("variants.{}.images.files.0", variant.id).as_str(),
            "The Image field",
        )]);

    let files: Vec<String> = disk.all_files("").try_collect().await?;

    assert!(files.is_empty());
    Ok(())
}

#[laravel::test]
async fn should_store_a_valid_image_on_a_variant(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = store_and_update_configurable_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    let variant = variants(&product)
        .await?
        .into_iter()
        .next()
        .expect("the product has variants");

    let payload = configurable_payload_with_variant_images(&product, json!({})).await?;

    // `putJson` with an `UploadedFile` sends the file alongside the JSON fields.
    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .attach(
            &format!("variants[{}][images][files][0]", variant.id),
            // `UploadedFile::fake()->image('photo.png')`: a 10x10 PNG.
            Attachment::fake_image("photo.png", 10, 10),
        )
        .form(form_fields(payload))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let image = ProductImage::query()
        .filter(ProductImage::product_id.eq(variant.id))
        .sole()
        .await?;

    disk.assert_exists(&image.path).await;
    Ok(())
}

// The variant drawer appends its new images as `variants[id][images][files][]`.
#[laravel::test]
async fn should_store_an_image_the_variant_drawer_appends_to_its_list(app: Application) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = store_and_update_configurable_product(&app).await?;
    let admin = login_as_admin().await?;

    let variant = variants(&product)
        .await?
        .into_iter()
        .next()
        .expect("the product has variants");

    let payload = configurable_payload_with_variant_images(&product, json!({})).await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .attach(
            &format!("variants[{}][images][files][]", variant.id),
            Attachment::fake_image("photo.png", 10, 10),
        )
        .form(form_fields(payload))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let image = ProductImage::query()
        .filter(ProductImage::product_id.eq(variant.id))
        .sole()
        .await?;

    disk.assert_exists(&image.path).await;
    Ok(())
}

#[laravel::test]
async fn should_keep_a_stored_image_of_a_variant_when_the_form_sends_only_its_id(
    app: Application,
) -> laravel::Result<()> {
    let disk = fake_default_disk()?;

    let product = store_and_update_configurable_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    let variant = variants(&product)
        .await?
        .into_iter()
        .next()
        .expect("the product has variants");

    let image = create!(ProductImage {
        product_id: variant.id,
        r#type: "images",
        path: format!("products/{}/hf83ndkq.webp", variant.id),
        position: 1u32,
    })
    .await?;

    storage::put(&image.path, "image-contents").await?;

    let mut files = Map::new();
    files.insert(image.id.to_string(), json!(""));

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(configurable_payload_with_variant_images(&product, Value::Object(files)).await?)
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    disk.assert_exists(&image.path).await;

    let kept = ProductImage::query()
        .filter(ProductImage::product_id.eq(variant.id))
        .sole()
        .await?;

    assert_eq!(kept.id, image.id);
    Ok(())
}

// Update Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_configurable_product_update(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_configurable_product(&[100.0, 200.0]).await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sku", "url_key", "name", "short_description", "description"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_boolean_fields_have_invalid_values_on_configurable_product_update(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_configurable_product(&[100.0, 200.0]).await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "visible_individually": "invalid",
            "status": "invalid",
            "guest_checkout": "invalid",
            "new": "invalid",
            "featured": "invalid",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["visible_individually", "status", "guest_checkout", "new", "featured"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_configurable_product_and_all_its_variants(app: Application) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    let admin = login_as_admin().await?;

    let product_id = product.id;

    let variant_ids: Vec<u32> = variants(&product).await?.iter().map(|variant| variant.id).collect();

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

    app.assert_database_missing("product_super_attributes", json!({ "product_id": product_id }))
        .await;

    for variant_id in variant_ids {
        app.assert_database_missing("products", json!({ "id": variant_id }))
            .await;

        app.assert_database_missing("product_flat", json!({ "product_id": variant_id }))
            .await;

        app.assert_database_missing("product_attribute_values", json!({ "product_id": variant_id }))
            .await;

        app.assert_database_missing("product_inventories", json!({ "product_id": variant_id }))
            .await;
    }
    Ok(())
}

// Variations

#[laravel::test]
async fn should_give_the_admin_panel_the_variations_of_a_configurable_product_without_the_storefront_image_urls(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_configurable_product(&app).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with(
            "admin.catalog.products.configurable.options",
            vec![product.id.into()],
        ))
        .with_session(admin_session(&admin))
        .header("accept", "application/json")
        .await;

    response
        .assert_ok()
        .assert_json_structure(json!({ "data": ["attributes", "index"] }))
        .assert_json_missing_path("data.variant_images")
        .assert_json_missing_path("data.variant_videos")
        .assert_json_missing_path("data.variant_prices");

    // `'attributes' => [['id', 'code', 'label', 'swatch_type', 'options']]`: the first attribute
    // has these keys (a structure here can only key into objects, not index into a list).
    let body = response.json();
    let first_attribute = body["data"]["attributes"][0]
        .as_object()
        .expect("data.attributes.0 is an object");

    for key in ["id", "code", "label", "swatch_type", "options"] {
        assert!(
            first_attribute.contains_key(key),
            "`data.attributes.0.{key}` is missing"
        );
    }

    assert!(!response.text().contains("cache/"));
    Ok(())
}
