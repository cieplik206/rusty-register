//! Port of `packages/Webkul/Product/tests/Unit/Types/SimpleTypeTest.php`.
//!
//! `Cart::setCart($cart)` before `prepareForCart` becomes the cart handed to it.

use app::events::ProductUpdated;
use app::models::attribute::Attribute;
use app::models::checkout::{Cart, CartItem};
use app::models::customer::CustomerGroup;
use app::models::product::{Product, ProductAttributeValue, ProductCustomerGroupPrice};
use app::product::type_instance::{InsufficientProductInventory, type_instance};
use app::support::core;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::product::{create_simple_product, decimal, fresh, set_product_stock};
use crate::support::{assert_price, set_config};

/// The id of the attribute of the code.
async fn attribute_id(code: &str) -> laravel::Result<u32> {
    Ok(Attribute::query()
        .filter(Attribute::code.eq(code))
        .first()
        .await?
        .expect("the attribute is seeded")
        .id)
}

/// `repriceProduct($product, $price)`: the product's price changed and the product reindexed.
async fn reprice_product(product: &Product, price: f64) -> laravel::Result<Product> {
    let price_id = attribute_id("price").await?;

    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(price_id))
        { float_value: decimal(price) })
    .await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    fresh(product).await
}

/// `core()->getCurrentChannelCode()`.
async fn current_channel_code() -> laravel::Result<String> {
    core::load()
        .await?
        .current_channel_code()
        .map(str::to_owned)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `core()->getGuestCustomerGroup()->id`.
async fn guest_customer_group_id() -> laravel::Result<u32> {
    Ok(CustomerGroup::query()
        .filter(CustomerGroup::code.eq("guest"))
        .first()
        .await?
        .expect("the guest group is seeded")
        .id)
}

/// `$product->name`.
async fn name_of(product: &Product) -> laravel::Result<String> {
    Ok(product
        .attribute_value("name")
        .await?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

/// A field of a cart line as a number.
fn number(line: &Value, key: &str) -> f64 {
    match &line[key] {
        Value::String(text) => text.parse().unwrap_or_default(),
        other => other.as_f64().unwrap_or_default(),
    }
}

// Saleability

#[laravel::test]
async fn should_be_for_sale_while_active_and_in_stock(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;

    assert!(type_instance(&product).is_saleable().await?);

    Ok(())
}

#[laravel::test]
async fn should_not_be_for_sale_once_out_of_stock(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 0).await?;

    assert!(!type_instance(&product).is_saleable().await?);

    Ok(())
}

#[laravel::test]
async fn should_be_for_sale_out_of_stock_when_back_orders_are_allowed(_app: Application) -> laravel::Result<()> {
    set_config(&[("catalog.inventory.stock_options.back_orders", json!("1"))]).await?;

    let product = set_product_stock(&create_simple_product(json!({})).await?, 0).await?;

    assert!(type_instance(&product).is_saleable().await?);

    Ok(())
}

#[laravel::test]
async fn should_not_be_for_sale_while_inactive(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({
        "status": { "boolean_value": false, "channel": current_channel_code().await? },
    }))
    .await?;

    assert!(!type_instance(&product).is_saleable().await?);

    Ok(())
}

#[laravel::test]
async fn should_have_enough_of_any_quantity_when_its_stock_is_not_managed(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({
        "manage_stock": { "boolean_value": false, "channel": current_channel_code().await? },
    }))
    .await?;

    set_product_stock(&product, 0).await?;

    assert!(type_instance(&product).have_sufficient_quantity(1000).await?);

    Ok(())
}

#[laravel::test]
async fn should_only_be_available_on_the_channels_it_is_assigned_to(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let current_channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .expect("there is a current channel");

    assert!(product.is_available_in_channel(None).await?);
    assert!(!product.is_available_in_channel(Some(current_channel_id + 1000)).await?);

    Ok(())
}

// Cart Lines

#[laravel::test]
async fn should_price_a_cart_line_from_the_final_price_and_the_quantity(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(
        &create_simple_product(json!({ "price": { "float_value": 100 } })).await?,
        10,
    )
    .await?;

    let cart = Cart::factory().create().await?;

    let lines = type_instance(&product)
        .prepare_for_cart(&cart, json!({ "product_id": product.id, "quantity": 3 }))
        .await?;
    let line = &lines[0];

    assert_eq!(line["product_id"], json!(product.id));
    assert_eq!(line["sku"], json!(product.sku));
    assert_eq!(line["type"], json!("simple"));
    assert_eq!(line["quantity"], json!(3));
    assert_price(100.0, number(line, "base_price"), None);
    assert_price(300.0, number(line, "base_total"), None);

    Ok(())
}

#[laravel::test]
async fn should_refuse_a_cart_line_beyond_the_stock(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(&create_simple_product(json!({})).await?, 2).await?;

    let cart = Cart::factory().create().await?;

    let error = type_instance(&product)
        .prepare_for_cart(&cart, json!({ "product_id": product.id, "quantity": 5 }))
        .await
        .expect_err("a cart line beyond the stock was prepared");

    assert!(
        error.downcast_ref::<InsufficientProductInventory>().is_some(),
        "{error:#}"
    );

    Ok(())
}

#[laravel::test]
async fn should_treat_a_missing_quantity_as_one(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    assert_eq!(type_instance(&product).handle_quantity(0), 1);
    assert_eq!(type_instance(&product).handle_quantity(4), 4);

    Ok(())
}

#[laravel::test]
async fn should_recognise_a_cart_line_for_the_same_product_with_the_same_customizable_options(
    _app: Application,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    let id = product.id;

    let r#type = type_instance(&product);

    assert!(r#type.compare_options(&json!({ "product_id": id }), &json!({ "product_id": id })));
    assert!(!r#type.compare_options(&json!({ "product_id": id }), &json!({ "product_id": id + 1 })));
    assert!(r#type.compare_options(
        &json!({ "product_id": id, "customizable_options": { "1": "red" } }),
        &json!({ "product_id": id, "customizable_options": { "1": "red" } }),
    ));
    assert!(!r#type.compare_options(
        &json!({ "product_id": id, "customizable_options": { "1": "red" } }),
        &json!({ "product_id": id, "customizable_options": { "1": "blue" } }),
    ));
    assert!(!r#type.compare_options(
        &json!({ "product_id": id, "customizable_options": { "1": "red" } }),
        &json!({ "product_id": id }),
    ));

    Ok(())
}

#[laravel::test]
async fn should_reprice_a_cart_item_once_the_price_of_its_product_changes(_app: Application) -> laravel::Result<()> {
    let product = set_product_stock(
        &create_simple_product(json!({ "price": { "float_value": 100 } })).await?,
        10,
    )
    .await?;

    let cart = Cart::factory().create().await?;

    let item = create!(CartItem::factory() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        name: name_of(&product).await?,
        r#type: "simple",
        quantity: 2u32,
        price: decimal(100.0),
        base_price: decimal(100.0),
        price_incl_tax: decimal(100.0),
        base_price_incl_tax: decimal(100.0),
        total: decimal(200.0),
        base_total: decimal(200.0),
        total_incl_tax: decimal(200.0),
        base_total_incl_tax: decimal(200.0),
        additional: json!({ "product_id": product.id, "quantity": 2 }),
    })
    .await?;

    let product = reprice_product(&product, 80.0).await?;

    let result = type_instance(&product).validate_cart_item(&item).await?;

    let item = CartItem::query().find_or_fail(item.id).await?;
    assert!(!result.is_item_inactive());
    assert_price(80.0, item.base_price.to_f64().unwrap_or_default(), None);
    assert_price(160.0, item.base_total.to_f64().unwrap_or_default(), None);

    Ok(())
}

#[laravel::test]
async fn should_flag_a_cart_item_whose_product_went_inactive(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let cart = Cart::factory().create().await?;

    let item = create!(CartItem::factory().adjust_product() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        name: name_of(&product).await?,
        r#type: "simple",
        quantity: 1u32,
        additional: json!({ "product_id": product.id, "quantity": 1 }),
    })
    .await?;

    let status_id = attribute_id("status").await?;
    update!(ProductAttributeValue::query()
        .filter(ProductAttributeValue::product_id.eq(product.id))
        .filter(ProductAttributeValue::attribute_id.eq(status_id))
        { boolean_value: false })
    .await?;

    let product = fresh(&product).await?;
    let item = CartItem::query().find_or_fail(item.id).await?;
    assert!(
        type_instance(&product)
            .validate_cart_item(&item)
            .await?
            .is_item_inactive()
    );

    Ok(())
}

// Customer Group Prices

#[laravel::test]
async fn should_apply_the_customer_group_price_of_the_quantity_tier_reached(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    create!(ProductCustomerGroupPrice::factory() {
        product_id: product.id,
        customer_group_id: guest_customer_group_id().await?,
        qty: 5,
        value_type: "fixed",
        value: decimal(80.0),
    })
    .await?;

    let r#type = type_instance(&product);

    assert_price(100.0, r#type.customer_group_price(&product, 1).await?, None);
    assert_price(80.0, r#type.customer_group_price(&product, 5).await?, None);
    assert_price(80.0, r#type.customer_group_price(&product, 9).await?, None);

    Ok(())
}

#[laravel::test]
async fn should_apply_a_percentage_customer_group_discount(_app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({ "price": { "float_value": 200 } })).await?;

    create!(ProductCustomerGroupPrice::factory() {
        product_id: product.id,
        customer_group_id: guest_customer_group_id().await?,
        qty: 1,
        value_type: "discount",
        value: decimal(25.0),
    })
    .await?;

    assert_price(
        150.0,
        type_instance(&product).customer_group_price(&product, 1).await?,
        None,
    );

    Ok(())
}
