//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/GroupedTest.php`.

use app::models::product::{Product, ProductFlat};
use app::support::translator::{self, trans};
use laravel::testing::prelude::*;
use serde_json::{Map, json};

use crate::support::product::{create_grouped_product, default_channel_code, store_and_update_grouped_product};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Store

#[laravel::test]
async fn should_store_a_grouped_product_and_redirect_to_edit(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let sku = fake(|fake| fake.uuid().to_string());

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "grouped",
            "attribute_family_id": 1,
            "sku": sku,
        }))
        .await
        .assert_ok()
        .assert_json_structure(json!({ "data": ["redirect_url"] }));

    let product = Product::query().filter(Product::sku.eq(&sku)).first().await?;

    let product = product.expect("the product is stored");
    assert_eq!(product.r#type, "grouped");
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_grouped_product(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_grouped_product(&[100.0, 200.0]).await?;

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
    let product = store_and_update_grouped_product(&app).await?;

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    let flat = flat.expect("the product_flat row exists");
    assert_eq!(flat.sku, product.sku);
    assert_eq!(flat.r#type.as_deref(), Some("grouped"));
    assert_eq!(flat.name.as_deref(), Some("Test Grouped Product"));
    assert!(flat.price.is_none());
    assert!(flat.weight.is_none());
    assert_eq!(flat.status, Some(true));
    assert_eq!(flat.visible_individually, Some(true));
    Ok(())
}

// Grouped Product Links — Via Real Store + Update Flow

#[laravel::test]
async fn should_create_grouped_product_links_after_store_and_update(app: Application) -> laravel::Result<()> {
    let mut product = store_and_update_grouped_product(&app).await?;

    product.load(Product::grouped_products).await?;

    assert_eq!(product.grouped_products.len(), 2);

    let first_link = product.grouped_products.iter().find(|link| link.sort_order == 0);

    let first_link = first_link.expect("the link sorted first exists");
    assert_eq!(first_link.qty, 5);

    let second_link = product.grouped_products.iter().find(|link| link.sort_order == 1);

    let second_link = second_link.expect("the link sorted second exists");
    assert_eq!(second_link.qty, 10);
    Ok(())
}

#[laravel::test]
async fn should_update_grouped_product_link_quantities(app: Application) -> laravel::Result<()> {
    let mut product = store_and_update_grouped_product(&app).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    product.load(Product::grouped_products).await?;

    let mut links = Map::new();

    for (key, grouped_product) in product.grouped_products.iter().enumerate() {
        links.insert(
            grouped_product.id.to_string(),
            json!({
                "associated_product_id": grouped_product.associated_product_id,
                "sort_order": key,
                "qty": 99,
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
            "links": links,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    for (id, link) in &links {
        app.assert_database_has(
            "product_grouped_products",
            json!({
                "id": id.parse::<u32>().expect("the key is a grouped product id"),
                "associated_product_id": link["associated_product_id"],
                "qty": 99,
            }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn should_not_create_inventory_for_a_grouped_product(app: Application) -> laravel::Result<()> {
    let product = store_and_update_grouped_product(&app).await?;

    app.assert_database_missing("product_inventories", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

// Update Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_grouped_product_update(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let product = create_grouped_product(&[100.0, 200.0]).await?;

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
async fn should_delete_a_grouped_product_and_clean_up_all_related_tables(app: Application) -> laravel::Result<()> {
    let product = store_and_update_grouped_product(&app).await?;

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

    app.assert_database_missing("product_grouped_products", json!({ "product_id": product_id }))
        .await;
    Ok(())
}
