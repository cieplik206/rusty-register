//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/Types/VirtualTest.php`.

use app::models::product::{Product, ProductFlat, ProductInventoryIndex, ProductPriceIndex};
use app::support::translator::{self, trans};
use laravel::testing::prelude::*;
use serde_json::json;

use super::{attribute_values, float, text, value_of};
use crate::support::product::{
    create_virtual_product, default_channel, default_channel_code, store_and_update_virtual_product,
};
use crate::support::{admin_session, assert_see_text, fake, login_as_admin, route, route_with};

// Store

#[laravel::test]
async fn should_store_a_virtual_product_and_redirect_to_edit(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let sku = fake(|fake| fake.uuid().to_string());

    app.post(route("admin.catalog.products.store"))
        .with_session(admin_session(&admin))
        .json(json!({
            "type": "virtual",
            "attribute_family_id": 1,
            "sku": sku,
        }))
        .await
        .assert_ok()
        .assert_json_structure(json!({ "data": ["redirect_url"] }));

    let product = Product::query().filter(Product::sku.eq(&sku)).first().await?;

    let product = product.expect("the product is stored");
    assert_eq!(product.r#type, "virtual");
    assert_eq!(product.attribute_family_id, Some(1));
    Ok(())
}

// Edit

#[laravel::test]
async fn should_return_the_edit_page_of_a_virtual_product(app: Application) -> laravel::Result<()> {
    let product = create_virtual_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.catalog.products.edit", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.catalog.products.edit.title", &[]));
    assert_see_text(&response, &text(&product.attribute_value("url_key").await?));
    assert_see_text(&response, &text(&product.attribute_value("name").await?));
    Ok(())
}

// Product Attribute Values — Via Real Store + Update Flow

#[laravel::test]
async fn should_persist_text_attribute_values_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let text_attributes = [
        "sku",
        "name",
        "url_key",
        "short_description",
        "description",
        "meta_title",
        "meta_keywords",
        "meta_description",
        "product_number",
    ];

    let values = attribute_values(&product).await?;

    for code in text_attributes {
        let attr_value = value_of(&values, code);

        let attr_value = attr_value.unwrap_or_else(|| panic!("Attribute value for '{code}' should exist."));
        assert!(
            attr_value.text_value.as_deref().is_some_and(|text| !text.is_empty()),
            "Text value for '{code}' should not be empty."
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_persist_boolean_attribute_values_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let boolean_attributes = ["new", "featured", "visible_individually", "guest_checkout"];

    let values = attribute_values(&product).await?;

    for code in boolean_attributes {
        let attr_value = value_of(&values, code);

        let attr_value = attr_value.unwrap_or_else(|| panic!("Attribute value for '{code}' should exist."));
        assert_eq!(
            attr_value.boolean_value,
            Some(true),
            "Boolean value for '{code}' should be true."
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_persist_channel_scoped_boolean_attribute_values_after_store_and_update(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let channel = default_channel_code().await?;

    let values = attribute_values(&product).await?;

    let attr_value = value_of(&values, "status");

    let attr_value = attr_value.expect("the status attribute value exists");
    assert_eq!(attr_value.boolean_value, Some(true));
    assert_eq!(attr_value.channel.as_deref(), Some(channel.as_str()));
    Ok(())
}

#[laravel::test]
async fn should_persist_price_as_float_attribute_value_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let values = attribute_values(&product).await?;
    let price_attr = value_of(&values, "price");

    let price_attr = price_attr.expect("the price attribute value exists");
    assert_eq!(float(price_attr.float_value.as_ref()), 149.99);
    Ok(())
}

#[laravel::test]
async fn should_not_create_weight_attribute_value_for_a_virtual_product(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let values = attribute_values(&product).await?;
    let weight_attr = value_of(&values, "weight");

    assert!(weight_attr.is_none());
    Ok(())
}

// Product Flat — Via Real Store + Update Flow

#[laravel::test]
async fn should_populate_product_flat_with_all_indexed_columns_after_store_and_update(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    let flat = flat.expect("the product_flat row exists");
    assert_eq!(flat.sku, product.sku);
    assert_eq!(flat.r#type.as_deref(), Some("virtual"));
    assert_eq!(flat.product_id, product.id);
    assert_eq!(flat.attribute_family_id, Some(1));
    assert_eq!(flat.name.as_deref(), Some("Test Virtual Product"));
    assert!(flat.url_key.as_deref().is_some_and(|url_key| !url_key.is_empty()));
    assert_eq!(
        flat.short_description.as_deref(),
        Some("A short description for the virtual product.")
    );
    assert_eq!(
        flat.description.as_deref(),
        Some("A full description paragraph for the virtual product.")
    );
    assert_eq!(flat.meta_title.as_deref(), Some("Virtual Meta Title"));
    assert_eq!(flat.meta_keywords.as_deref(), Some("virtual, test, product"));
    assert_eq!(
        flat.meta_description.as_deref(),
        Some("Virtual meta description for SEO.")
    );
    assert!(flat.product_number.as_deref().is_some_and(|number| !number.is_empty()));
    assert_eq!(float(flat.price.as_ref()), 149.99);
    assert!(flat.weight.is_none());
    assert_eq!(flat.status, Some(true));
    assert_eq!(flat.new, Some(true));
    assert_eq!(flat.featured, Some(true));
    assert_eq!(flat.visible_individually, Some(true));
    assert_eq!(flat.locale, Some(translator::locale()));
    assert_eq!(flat.channel, Some(default_channel_code().await?));
    Ok(())
}

// Inventory — Via Real Store + Update Flow

#[laravel::test]
async fn should_create_inventory_for_a_virtual_product(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    app.assert_database_has(
        "product_inventories",
        json!({
            "product_id": product.id,
            "inventory_source_id": 1,
        }),
    )
    .await;

    let inventory = product.inventories().first().await?.expect("the product has inventory");

    assert_eq!(inventory.qty, 50);
    Ok(())
}

// Channel Assignment — Via Real Store + Update Flow

#[laravel::test]
async fn should_assign_the_virtual_product_to_the_current_channel_after_update(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    app.assert_database_has(
        "product_channels",
        json!({
            "product_id": product.id,
            "channel_id": default_channel().await?.id,
        }),
    )
    .await;
    Ok(())
}

// Price and Inventory Indices — Via Real Store + Update Flow

#[laravel::test]
async fn should_create_price_indices_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let price_indices = ProductPriceIndex::query()
        .filter(ProductPriceIndex::product_id.eq(product.id))
        .get()
        .await?;

    assert!(!price_indices.is_empty());

    let first_index = &price_indices[0];

    assert_eq!(float(Some(&first_index.min_price)), 149.99);
    Ok(())
}

#[laravel::test]
async fn should_create_inventory_index_after_store_and_update(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    app.assert_database_has("product_inventory_indices", json!({ "product_id": product.id }))
        .await;

    let inventory_index = ProductInventoryIndex::query()
        .filter(ProductInventoryIndex::product_id.eq(product.id))
        .first()
        .await?
        .expect("the inventory index exists");

    assert_eq!(inventory_index.qty, 50);
    Ok(())
}

// Update — Change Values and Verify

#[laravel::test]
async fn should_update_a_virtual_product_and_reflect_changes_in_all_related_tables(
    app: Application,
) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    // The bench signed an admin in, who stays signed in for the rest of the test.
    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.attribute_value("url_key").await?,
            "name": "Changed Virtual Name",
            "short_description": "Changed virtual short.",
            "description": "Changed virtual description.",
            "price": 29.99,
            "channel": default_channel_code().await?,
            "locale": translator::locale(),
            "status": 1,
            "visible_individually": 1,
            "new": 0,
            "featured": 0,
            "guest_checkout": 1,
        }))
        .await
        .assert_redirect_to(route("admin.catalog.products.index"));

    let flat = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?
        .expect("the product_flat row exists");

    assert_eq!(flat.name.as_deref(), Some("Changed Virtual Name"));
    assert_eq!(flat.short_description.as_deref(), Some("Changed virtual short."));
    assert_eq!(float(flat.price.as_ref()), 29.99);
    assert!(!flat.new.unwrap_or(false));
    assert!(!flat.featured.unwrap_or(false));

    let updated_product = Product::query().find_or_fail(product.id).await?;

    let values = attribute_values(&updated_product).await?;

    let name_attr = value_of(&values, "name").expect("the name attribute value exists");
    assert_eq!(name_attr.text_value.as_deref(), Some("Changed Virtual Name"));

    let price_attr = value_of(&values, "price").expect("the price attribute value exists");
    assert_eq!(float(price_attr.float_value.as_ref()), 29.99);
    Ok(())
}

// Update Validation

#[laravel::test]
async fn should_fail_validation_when_required_fields_are_missing_on_virtual_product_update(
    app: Application,
) -> laravel::Result<()> {
    let product = create_virtual_product(json!({})).await?;

    let admin = login_as_admin().await?;

    app.put(route_with("admin.catalog.products.update", vec![product.id.into()]))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["sku", "url_key", "name", "price", "short_description", "description"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_boolean_fields_have_invalid_values_on_virtual_product_update(
    app: Application,
) -> laravel::Result<()> {
    let product = create_virtual_product(json!({})).await?;

    let admin = login_as_admin().await?;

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
async fn should_delete_a_virtual_product_and_clean_up_all_related_tables(app: Application) -> laravel::Result<()> {
    let product = store_and_update_virtual_product(&app, json!({})).await?;

    let product_id = product.id;

    let admin = login_as_admin().await?;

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

    app.assert_database_missing("product_inventories", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_channels", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_price_indices", json!({ "product_id": product_id }))
        .await;

    app.assert_database_missing("product_inventory_indices", json!({ "product_id": product_id }))
        .await;
    Ok(())
}
