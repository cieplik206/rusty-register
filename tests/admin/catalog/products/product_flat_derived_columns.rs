//! Port of `packages/Webkul/Admin/tests/Feature/Catalog/Products/ProductFlatDerivedColumnsTest.php`.

use app::models::attribute::{Attribute, AttributeFamily};
use app::models::category::{Category, CategoryTranslation};
use app::models::inventory::InventorySource;
use app::models::product::{Product, ProductAttributeValue, ProductFlat, ProductImage, ProductInventory};
use app::product::indexers::FlatIndexer;
use app::support::routes::Param;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

use crate::support::product::{create_simple_product, default_channel_code, fresh};
use crate::support::{admin_session, login_as_admin, route_with};

/// `reindex($product)`: rebuilds the whole flat row of a product.
async fn reindex(product: &Product) -> laravel::Result<()> {
    FlatIndexer.refresh(&fresh(product).await?).await
}

/// `refreshDerived($product)`: recomputes only the derived columns of a product's flat row.
async fn refresh_derived(product: &Product) -> laravel::Result<()> {
    FlatIndexer.refresh_derived_columns(&[product.id]).await
}

/// `flatColumn($product, $column)`: the flat row a product's columns are read from.
async fn flat_row(product: &Product) -> laravel::Result<ProductFlat> {
    let row = ProductFlat::query()
        .filter(ProductFlat::product_id.eq(product.id))
        .first()
        .await?;

    Ok(row.expect("the product has a flat row"))
}

/// `addInventory($product, $qty)`: stocks a product in a new inventory source.
async fn add_inventory(product: &Product, qty: i32) -> laravel::Result<()> {
    let source = InventorySource::factory().create().await?;

    create!(ProductInventory {
        product_id: product.id,
        inventory_source_id: source.id,
        qty: qty,
        vendor_id: 0,
    })
    .await?;
    Ok(())
}

/// `addImage($product, $name, $position)`: attaches an image to a product at the given position.
async fn add_image(product: &Product, name: &str, position: u32) -> laravel::Result<()> {
    create!(ProductImage {
        product_id: product.id,
        r#type: "images",
        path: format!("products/{}/{name}", product.id),
        position: position,
    })
    .await?;
    Ok(())
}

/// `reorderImages($product)`: swaps the positions of a product's first two images and recomputes
/// the derived columns.
async fn reorder_images(product: &Product) -> laravel::Result<()> {
    let images = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position)
        .get()
        .await?;

    db::table("product_images")
        .filter(col("id").eq(images[0].id))
        .update(values! { position: 2 })
        .await?;

    db::table("product_images")
        .filter(col("id").eq(images[1].id))
        .update(values! { position: 1 })
        .await?;

    refresh_derived(product).await
}

/// `addCategory($product, $name)`: files a product under a new category carrying the given name.
async fn add_category(product: &Product, name: &str) -> laravel::Result<Category> {
    let category = Category::factory().create().await?;

    create!(CategoryTranslation::factory() {
        category_id: category.id,
        name: name,
        locale: "en",
    })
    .await?;

    product.categories().attach(&category).await?;

    Ok(category)
}

/// `ProductInventory::query()->where('product_id', $product->id)->delete()`.
async fn delete_inventories(product: &Product) -> laravel::Result<()> {
    ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .delete()
        .await?;
    Ok(())
}

/// `Attribute::query()->where('code', 'manage_stock')->first()`.
async fn manage_stock_attribute() -> laravel::Result<Attribute> {
    let attribute = Attribute::query()
        .filter(Attribute::code.eq("manage_stock"))
        .first()
        .await?;

    Ok(attribute.expect("the installer seeds the manage_stock attribute"))
}

// Quantity

#[laravel::test]
async fn should_total_the_quantity_across_every_inventory_source(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let existing: i32 = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product.id))
        .get()
        .await?
        .iter()
        .map(|inventory| inventory.qty)
        .sum();

    add_inventory(&product, 40).await?;

    add_inventory(&product, 2).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.quantity.unwrap_or_default(), existing + 42);
    Ok(())
}

#[laravel::test]
async fn should_leave_the_quantity_empty_for_a_product_that_keeps_no_stock_of_its_own(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    delete_inventories(&product).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.quantity, None);
    Ok(())
}

#[laravel::test]
async fn should_follow_a_change_in_stock(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    delete_inventories(&product).await?;

    add_inventory(&product, 5).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.quantity.unwrap_or_default(), 5);

    db::table("product_inventories")
        .filter(col("product_id").eq(product.id))
        .update(values! { qty: 9 })
        .await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.quantity.unwrap_or_default(), 9);
    Ok(())
}

// Images

#[laravel::test]
async fn should_count_the_images_of_a_product(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_image(&product, "one.webp", 1).await?;

    add_image(&product, "two.webp", 2).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.images_count.unwrap_or_default(), 2);
    Ok(())
}

#[laravel::test]
async fn should_count_no_images_for_a_product_without_any(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.images_count.unwrap_or_default(), 0);
    Ok(())
}

#[laravel::test]
async fn should_hold_the_first_image_by_position_as_the_base_image(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_image(&product, "second.webp", 2).await?;

    add_image(&product, "first.webp", 1).await?;

    refresh_derived(&product).await?;

    assert_eq!(
        flat_row(&product).await?.base_image,
        Some(format!("products/{}/first.webp", product.id))
    );
    Ok(())
}

#[laravel::test]
async fn should_leave_the_base_image_empty_for_a_product_without_images(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.base_image, None);
    Ok(())
}

#[laravel::test]
async fn should_follow_the_image_order_rather_than_the_order_the_images_were_uploaded(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_image(&product, "first-uploaded.webp", 1).await?;

    add_image(&product, "second-uploaded.webp", 2).await?;

    refresh_derived(&product).await?;

    assert_eq!(
        flat_row(&product).await?.base_image,
        Some(format!("products/{}/first-uploaded.webp", product.id))
    );

    reorder_images(&product).await?;

    assert_eq!(
        flat_row(&product).await?.base_image,
        Some(format!("products/{}/second-uploaded.webp", product.id))
    );
    Ok(())
}

#[laravel::test]
async fn should_agree_with_the_base_image_the_product_itself_reports(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_image(&product, "first-uploaded.webp", 1).await?;

    add_image(&product, "second-uploaded.webp", 2).await?;

    reorder_images(&product).await?;

    // `$product->fresh()->images->first()`: the images relation orders by position.
    let first_image = ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position)
        .first()
        .await?
        .expect("the product has images");

    assert_eq!(flat_row(&product).await?.base_image, Some(first_image.path));
    Ok(())
}

#[laravel::test]
async fn should_show_the_reordered_image_in_the_products_listing(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_image(&product, "first-uploaded.webp", 1).await?;

    add_image(&product, "second-uploaded.webp", 2).await?;

    reorder_images(&product).await?;

    let admin = login_as_admin().await?;

    app.get(route_with(
        "admin.catalog.products.index",
        vec![Param::Named(
            "filters[product_id][0]".to_owned(),
            product.id.to_string(),
        )],
    ))
    .with_session(admin_session(&admin))
    .header("accept", "application/json")
    .header("X-Requested-With", "XMLHttpRequest")
    .await
    .assert_ok()
    .assert_json_count_at("records", 1)
    .assert_json_path(
        "records.0.base_image",
        storage::url(&format!("products/{}/second-uploaded.webp", product.id)).await?,
    );
    Ok(())
}

// Attribute Family

#[laravel::test]
async fn should_hold_the_name_of_the_attribute_family(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    refresh_derived(&product).await?;

    let family = AttributeFamily::find_or_fail(product.attribute_family_id.unwrap_or_default()).await?;

    assert_eq!(flat_row(&product).await?.attribute_family_name, Some(family.name));
    Ok(())
}

#[laravel::test]
async fn should_follow_a_renamed_attribute_family(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    db::table("attribute_families")
        .filter(col("id").eq(product.attribute_family_id))
        .update(values! { name: "Renamed Family" })
        .await?;

    refresh_derived(&product).await?;

    assert_eq!(
        flat_row(&product).await?.attribute_family_name.as_deref(),
        Some("Renamed Family")
    );
    Ok(())
}

// Categories

#[laravel::test]
async fn should_list_every_category_a_product_is_filed_under(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    add_category(&product, "Alpha Category").await?;

    add_category(&product, "Beta Category").await?;

    refresh_derived(&product).await?;

    assert_eq!(
        flat_row(&product).await?.category_name.as_deref(),
        Some("Alpha Category, Beta Category")
    );
    Ok(())
}

#[laravel::test]
async fn should_leave_the_categories_empty_for_an_uncategorised_product(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.category_name, None);
    Ok(())
}

#[laravel::test]
async fn should_follow_a_renamed_category(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let category = add_category(&product, "Before Rename").await?;

    refresh_derived(&product).await?;

    assert_eq!(
        flat_row(&product).await?.category_name.as_deref(),
        Some("Before Rename")
    );

    db::table("category_translations")
        .filter(col("category_id").eq(category.id))
        .filter(col("locale").eq("en"))
        .update(values! { name: "After Rename" })
        .await?;

    refresh_derived(&product).await?;

    assert_eq!(flat_row(&product).await?.category_name.as_deref(), Some("After Rename"));
    Ok(())
}

// Manage Stock

#[laravel::test]
async fn should_take_the_manage_stock_flag_from_the_attribute_default_when_a_product_never_set_it(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let attribute = manage_stock_attribute().await?;

    ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(attribute.id))
        .delete()
        .await?;

    reindex(&product).await?;

    assert_eq!(
        i32::from(flat_row(&product).await?.manage_stock.unwrap_or_default()),
        attribute.default_value.unwrap_or_default()
    );
    Ok(())
}

#[laravel::test]
async fn should_hold_the_manage_stock_flag_a_product_turned_off(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let attribute = manage_stock_attribute().await?;

    let channel = default_channel_code().await?;

    ProductAttributeValue::update_or_create(
        ProductAttributeValue::product_id.eq(product.id)
            & ProductAttributeValue::attribute_id.eq(attribute.id)
            & ProductAttributeValue::channel.eq(channel.clone()),
        create!(ProductAttributeValue {
            boolean_value: Some(false),
            unique_id: Some(format!("{channel}|{}|{}", product.id, attribute.id)),
            ..
        }),
    )
    .await?;

    reindex(&product).await?;

    assert_eq!(i32::from(flat_row(&product).await?.manage_stock.unwrap_or_default()), 0);
    Ok(())
}
