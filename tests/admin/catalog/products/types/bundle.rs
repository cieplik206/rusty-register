//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/BundleTest.php`.

use app::models::product::{Product, ProductBundleOption, ProductFlat};
use app::support::translator::{self, trans};
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};

use crate::support::product::{create_bundle_product, default_channel_code, store_and_update_bundle_product};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

/// `$product->bundle_options`, each with its option products loaded.
async fn bundle_options(product: &Product) -> laravel::Result<Vec<ProductBundleOption>> {
    ProductBundleOption::query()
        .filter(ProductBundleOption::product_id.eq(product.id))
        .with(ProductBundleOption::bundle_option_products)
        .get()
        .await
}

// Store

#[laravel::test]
async fn should_store_a_bundle_product_and_redirect_to_edit(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let sku = fake(|fake| fake.uuid().to_string());

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "bundle",
            "attribute_family_id": 1,
            "sku": sku,
        }))
        .await
        .assert_ok()
        .assert_json_structure(json!({ "data": ["redirect_url"] }));

    let product = Product::query().filter(Product::sku.eq(&sku)).first().await?;

    let product = product.expect("the product is stored");
    assert_eq!(product.r#type, "bundle");
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_bundle_product(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_bundle_product(&[100.0, 200.0]).await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.edit.title", &[]));
    response.assert_see(&product.sku);
    Ok(())
}

// Product Flat — Via Real Store + Update Flow

#[laravel::test]
async fn should_populate_product_flat_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_bundle_product(&app).await?;

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    let flat = flat.expect("the product_flat row exists");
    assert_eq!(flat.sku, product.sku);
    assert_eq!(flat.r#type.as_deref(), Some("bundle"));
    assert_eq!(flat.name.as_deref(), Some("Test Bundle Product"));
    assert!(flat.price.is_none());
    assert!(flat.weight.is_none());
    assert_eq!(flat.status, Some(true));
    assert_eq!(flat.visible_individually, Some(true));
    Ok(())
}

// Bundle Options — Via Real Store + Update Flow

#[laravel::test]
async fn should_create_bundle_options_with_products_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_bundle_product(&app).await?;

    let options = bundle_options(&product).await?;

    assert_eq!(options.len(), 1);

    let option = &options[0];

    assert_eq!(option.r#type, "select");
    assert!(option.is_required);
    assert_eq!(option.bundle_option_products.len(), 2);

    app.assert_database_has(
        "product_bundle_option_translations",
        json!({
            "product_bundle_option_id": option.id,
            "locale": translator::locale(),
            "label": "Select Color",
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_update_bundle_option_products(app: Application) -> laravel::Result<()> {
    let product = store_and_update_bundle_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    let options = bundle_options(&product).await?;

    let option = &options[0];

    let locale = translator::locale();

    let mut products = Map::new();

    for (key, option_product) in option.bundle_option_products.iter().enumerate() {
        products.insert(
            option_product.id.to_string(),
            json!({
                "product_id": option_product.product_id,
                "sort_order": key,
                "qty": 5,
                "is_default": if key == 0 { 1 } else { 0 },
            }),
        );
    }

    let mut bundle_option = Map::new();
    bundle_option.insert(locale.clone(), json!({ "label": "Updated Option Label" }));
    bundle_option.insert("type".into(), json!("radio"));
    bundle_option.insert("is_required".into(), json!("1"));
    bundle_option.insert("sort_order".into(), json!(0));
    bundle_option.insert("products".into(), Value::Object(products.clone()));

    let mut options_data = Map::new();
    options_data.insert(option.id.to_string(), Value::Object(bundle_option));

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.attribute_value("url_key").await?,
            "name": product.attribute_value("name").await?,
            "short_description": product.attribute_value("short_description").await?,
            "description": product.attribute_value("description").await?,
            "channel": default_channel_code().await?,
            "locale": locale,
            "status": 1,
            "visible_individually": 1,
            "guest_checkout": 1,
            "bundle_options": options_data,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    app.assert_database_has(
        "product_bundle_option_translations",
        json!({
            "product_bundle_option_id": option.id,
            "label": "Updated Option Label",
        }),
    )
    .await;

    for id in products.keys() {
        app.assert_database_has(
            "product_bundle_option_products",
            json!({
                "id": id.parse::<u32>().expect("the key is an option product id"),
                "qty": 5,
            }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_not_create_inventory_for_a_bundle_product(app: Application) -> laravel::Result<()> {
    let product = store_and_update_bundle_product(&app).await?;

    app.assert_database_missing("product_inventories", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

// Update Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_bundle_product_update(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_bundle_product(&[100.0, 200.0]).await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sku", "url_key", "name", "short_description", "description"]);
    Ok(())
}

// Delete

#[laravel::test]
async fn should_delete_a_bundle_product_and_clean_up_all_related_tables(app: Application) -> laravel::Result<()> {
    let product = store_and_update_bundle_product(&app).await?;

    let admin = login_as_admin().await?;

    let product_id = product.id;

    let option_ids: Vec<u32> = bundle_options(&product).await?.iter().map(|option| option.id).collect();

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

    app.assert_database_missing("product_bundle_options", json!({ "product_id": product_id }))
        .await;

    for option_id in option_ids {
        app.assert_database_missing(
            "product_bundle_option_products",
            json!({ "product_bundle_option_id": option_id }),
        )
        .await;
    }
    Ok(())
}
