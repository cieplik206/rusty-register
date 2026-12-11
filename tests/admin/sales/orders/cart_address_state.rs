//! Port of `packages/Webkul/Admin/tests/Feature/Sales/Orders/CartAddressStateTest.php`.

use app::checkout::cart::{Cart as CartFacade, CartSession};
use app::models::checkout::{Cart, CartItem};
use app::models::customer::Customer;
use app::support::core;
use app::support::faker::{e164_phone_number, safe_email};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sales::get_json;
use crate::support::product::{create_simple_product, decimal};
use crate::support::{admin_session, fake, login_as_admin, route_with};

/// A product attribute value as a number, `0` when unset (`$product->weight ?? 0`).
fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => 0.0,
    }
}

// Billing Address Validation

async fn should_fail_the_validation_when_the_billing_state_does_not_belong_to_the_selected_country_when_storing_the_cart_address(
    app: Application,
    state: &str,
) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let customer = Customer::factory().create().await?;

    let cart = create!(Cart::factory() {
        customer_id: customer.id,
        customer_first_name: customer.first_name.clone(),
        customer_last_name: customer.last_name.clone(),
        customer_email: customer.email.clone(),
        is_guest: false,
        is_active: false,
        items_count: None,
    })
    .await?;

    let price = number(&product.attribute_value("price").await?);
    let weight = number(&product.attribute_value("weight").await?);
    let converted_price = core::load().await?.convert_price(price, None).await?;

    create!(CartItem::factory() {
        cart_id: cart.id,
        product_id: product.id,
        sku: product.sku.clone(),
        quantity: 1u32,
        name: product.attribute_value("name").await?.as_str().map(str::to_owned),
        price: decimal(converted_price),
        base_price: decimal(price),
        total: decimal(converted_price),
        base_total: decimal(price),
        weight: decimal(weight),
        total_weight: decimal(weight),
        base_total_weight: decimal(weight),
        r#type: product.r#type.clone(),
        additional: json!({
            "product_id": product.id,
            "rating": "0",
            "is_buy_now": "0",
            "quantity": "1",
        }),
    })
    .await?;

    let facade = CartFacade::new(CartSession::default(), None);
    facade.set_cart(cart.clone()).await?;

    facade.collect_totals().await?;

    let admin = login_as_admin().await?;

    let (first_name, last_name, email, street, city, phone) = fake(|fake| {
        (
            fake.first_name(),
            fake.last_name(),
            safe_email(fake),
            fake.street_address(),
            fake.city(),
            e164_phone_number(fake),
        )
    });

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "billing": {
                "first_name": first_name,
                "last_name": last_name,
                "email": email,
                "address": [street],
                "city": city,
                "country": "IN",
                "state": state,
                "postcode": "110001",
                "phone": phone,
                "use_for_shipping": 1,
            },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["billing.state"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_the_validation_when_the_billing_state_does_not_belong_to_the_selected_country_when_storing_the_car_77c82bf6(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_billing_state_does_not_belong_to_the_selected_country_when_storing_the_cart_address(app, "CA").await
}

#[laravel::test]
async fn should_fail_the_validation_when_the_billing_state_does_not_belong_to_the_selected_country_when_storing_the_car_8ba3fd84(
    app: Application,
) -> laravel::Result<()> {
    should_fail_the_validation_when_the_billing_state_does_not_belong_to_the_selected_country_when_storing_the_cart_address(app, "XX").await
}
