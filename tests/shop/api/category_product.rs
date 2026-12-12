//! Port of `packages/Webkul/Shop/tests/Feature/API/CategoryProductTest.php`.

use app::models::category::Category;
use app::models::product::Product;
use app::product::types::minimal_price;
use app::support::routes::Param;
use app::support::translator;
use laravel::db::{self, col, values};
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};
use serde_json::{Value, json};

use crate::support::product::{create_simple_product, fresh};
use crate::support::shop::Shopper;
use crate::support::{fake, route_with};

/// `createTestCategory()`: a category with a translation in the current locale.
async fn create_test_category() -> laravel::Result<Category> {
    Category::factory().has_translations().create().await
}

/// `$product->categories()->sync($categoryIds)`.
async fn sync_categories(product: &Product, category_ids: &[u32]) -> laravel::Result<()> {
    db::table("product_categories")
        .filter(col("product_id").eq(product.id))
        .delete()
        .await?;

    for category_id in category_ids {
        db::table("product_categories")
            .insert(values! { product_id: product.id, category_id: *category_id })
            .await?;
    }

    Ok(())
}

/// `createCategoryProducts($category, $prices)`: products in the category, named "<prefix> a",
/// "<prefix> b", ... with the given prices and created a day apart. PHP defaults the prices to
/// `[100, 200, 300]`.
async fn create_category_products(category: &Category, prices: &[f64]) -> laravel::Result<Vec<Product>> {
    let prefix = fake(|fake| fake.alphanumeric(8)).to_lowercase();

    let count = prices.len() as i64;
    let mut products = Vec::new();

    for (index, price) in prices.iter().enumerate() {
        let letter = char::from(b'a' + index as u8);

        let product = create_simple_product(json!({
            "name": { "text_value": format!("{prefix} {letter}"), "locale": translator::locale() },
            "price": { "float_value": price },
        }))
        .await?;

        sync_categories(&product, &[category.id]).await?;

        update!(Product::query().filter(Product::id.eq(product.id)) {
            created_at: Some(laravel::now().minus((count - index as i64).days())),
        })
        .await?;

        products.push(fresh(&product).await?);
    }

    Ok(products)
}

/// `listedProductIds($category, $sort)`: the ids of the products the storefront lists for the
/// category in the sort order.
async fn listed_product_ids(shopper: &Shopper, category: &Category, sort: &str) -> Vec<u64> {
    let response = shopper
        .get_json(route_with(
            "shop.api.products.index",
            vec![
                Param::Named("category_id".into(), category.id.to_string()),
                Param::Named("sort".into(), sort.to_owned()),
            ],
        ))
        .await;
    response.assert_ok();

    match &response.json()["data"] {
        Value::Array(products) => products.iter().filter_map(|product| product["id"].as_u64()).collect(),
        _ => Vec::new(),
    }
}

fn ids(products: &[Product]) -> Vec<u64> {
    products.iter().map(|product| u64::from(product.id)).collect()
}

fn reversed(mut ids: Vec<u64>) -> Vec<u64> {
    ids.reverse();
    ids
}

// Listing

#[laravel::test]
async fn should_list_the_products_of_a_category(app: Application) -> laravel::Result<()> {
    let category = create_test_category().await?;

    let product = create_simple_product(json!({})).await?;

    sync_categories(&product, &[category.id]).await?;

    Shopper::new(&app)
        .get_json(route_with(
            "shop.api.products.index",
            vec![Param::Named("category_id".into(), category.id.to_string())],
        ))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", product.id);
    Ok(())
}

#[laravel::test]
async fn should_leave_out_the_products_of_other_categories(app: Application) -> laravel::Result<()> {
    let category = create_test_category().await?;

    let product = create_simple_product(json!({})).await?;

    sync_categories(&product, &[create_test_category().await?.id]).await?;

    Shopper::new(&app)
        .get_json(route_with(
            "shop.api.products.index",
            vec![Param::Named("category_id".into(), category.id.to_string())],
        ))
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);
    Ok(())
}

// Sorting

#[laravel::test]
async fn unavailable_products_follow_available_products_before_pagination(app: Application) -> laravel::Result<()> {
    let category = create_test_category().await?;
    let products = create_category_products(&category, &[10.0, 20.0, 30.0, 40.0]).await?;
    let [cheap, first, second, expensive] = products.as_slice() else {
        unreachable!()
    };
    db::table("product_inventory_indices")
        .filter(col("product_id").is_in([cheap.id, expensive.id]))
        .update(values! { qty: 0 })
        .await?;
    db::table("product_inventory_indices")
        .filter(col("product_id").is_in([first.id, second.id]))
        .update(values! { qty: 2 })
        .await?;
    let shopper = Shopper::new(&app);
    assert_eq!(
        listed_product_ids(&shopper, &category, "price-desc").await,
        reversed(ids(&products))
    );
    app::support::core::config::set("products.storefront.unavailable_last", json!(true));
    app::support::core::config::set("products.storefront.products_per_page", json!("2"));
    for (sort, page, expected) in [
        ("price-desc", 1, [second.id, first.id]),
        ("price-desc", 2, [expensive.id, cheap.id]),
        ("price-asc", 1, [first.id, second.id]),
        ("price-asc", 2, [cheap.id, expensive.id]),
    ] {
        shopper
            .get_json(format!(
                "/api/products?category_id={}&sort={sort}&page={page}",
                category.id
            ))
            .await
            .assert_ok()
            .assert_json_path("meta.total", 4)
            .assert_json_path("data.0.id", expected[0])
            .assert_json_path("data.1.id", expected[1])
            .assert_json_path("data.0.is_saleable", page == 1);
    }
    Ok(())
}

#[laravel::test]
async fn should_sort_the_products_of_a_category_by_name(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let category = create_test_category().await?;

    let products = create_category_products(&category, &[100.0, 200.0, 300.0]).await?;

    assert_eq!(
        listed_product_ids(&shopper, &category, "name-asc").await,
        ids(&products)
    );
    assert_eq!(
        listed_product_ids(&shopper, &category, "name-desc").await,
        reversed(ids(&products))
    );
    Ok(())
}

#[laravel::test]
async fn should_sort_the_products_of_a_category_by_the_date_they_were_created(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let category = create_test_category().await?;

    let products = create_category_products(&category, &[100.0, 200.0, 300.0]).await?;

    assert_eq!(
        listed_product_ids(&shopper, &category, "created_at-asc").await,
        ids(&products)
    );
    assert_eq!(
        listed_product_ids(&shopper, &category, "created_at-desc").await,
        reversed(ids(&products))
    );
    Ok(())
}

#[laravel::test]
async fn should_sort_the_products_of_a_category_by_price(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let category = create_test_category().await?;

    let products = create_category_products(&category, &[300.0, 100.0, 200.0]).await?;

    let mut by_price = Vec::new();
    for product in &products {
        by_price.push((minimal_price(product).await?, u64::from(product.id)));
    }
    by_price.sort_by(|a, b| a.0.total_cmp(&b.0));
    let by_price: Vec<u64> = by_price.into_iter().map(|(_, id)| id).collect();

    assert_eq!(listed_product_ids(&shopper, &category, "price-asc").await, by_price);
    assert_eq!(
        listed_product_ids(&shopper, &category, "price-desc").await,
        reversed(by_price)
    );
    Ok(())
}
