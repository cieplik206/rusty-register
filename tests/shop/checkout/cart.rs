//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CartTest.php`.

use app::models::checkout::{Cart, CartItem};
use app::models::product::Product;
use app::models::sales::Order;
use app::models::tax::{TaxCategory, TaxMap, TaxRate};
use app::support::core;
use app::support::routes::Param;
use app::support::translator::trans;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{complete_checkout_steps, customer_with_password, float, id_at, query_param, sign_in_through_the_form};
use crate::support::product::{
    create_configurable_product, create_simple_product, create_virtual_product, decimal, set_product_stock,
};
use crate::support::shop::{Shopper, create_coupon_cart_rule, data_get};
use crate::support::{assert_price, route, route_with, set_config};

/// `taxedProduct($price, $rate, $country)`: a simple product at the price, taxed at the rate for
/// shoppers in the country.
async fn taxed_product(price: f64, rate: f64, country: &str) -> laravel::Result<Product> {
    let tax_rate = create!(TaxRate::factory() {
        country: country,
        state: "",
        zip_code: Some("*".to_owned()),
        tax_rate: decimal(rate),
    })
    .await?;

    let tax_category = TaxCategory::factory().create().await?;

    create!(TaxMap::factory() {
        tax_category_id: tax_category.id,
        tax_rate_id: tax_rate.id,
    })
    .await?;

    let channel_code = core::load().await?.current_channel_code().map(str::to_owned);

    create_simple_product(json!({
        "price": { "float_value": price },
        "tax_category_id": { "integer_value": tax_category.id, "channel": channel_code },
    }))
    .await
}

/// `taxedCartWithCoupon($price, $productPrices, $applyTaxOn)`: a product taxed at 10% for India
/// in a customer's cart shipping to India, a 10% coupon applied under the tax settings, and the
/// cart the coupon left behind.
async fn taxed_cart_with_coupon(
    shopper: &Shopper,
    price: f64,
    product_prices: &str,
    apply_tax_on: &str,
) -> laravel::Result<TestResponse> {
    set_config(&[
        ("sales.taxes.calculation.based_on", json!("shipping_address")),
        ("sales.taxes.calculation.product_prices", json!(product_prices)),
        ("sales.taxes.calculation.apply_tax_on", json!(apply_tax_on)),
    ])
    .await?;

    let product = taxed_product(price, 10.0, "IN").await?;

    create_coupon_cart_rule(
        "TAXTEST10",
        json!({ "action_type": "by_percent", "discount_amount": 10 }),
        &[1, 2, 3],
    )
    .await?;

    shopper.login_as_customer(None).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "country": "IN",
                    "state": "DL",
                    "postcode": "110001",
                    "use_for_shipping": true,
                })),
            }),
        )
        .await
        .assert_ok();

    let response = shopper.apply_coupon("TAXTEST10").await;
    response.assert_ok();

    Ok(response)
}

fn number_at(response: &TestResponse, path: &str) -> f64 {
    float(&data_get(&response.json(), path))
}

fn buy_now_url(name: &str, token: &str) -> String {
    route_with(name, vec![Param::Named("buy_now".into(), token.to_owned())])
}

// Cart Display

/// `it('should display the cart with its totals')`, for one row of the `shoppers` dataset.
async fn displays_the_cart_with_its_totals(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper.add_product_to_cart(product.id, 2, json!({})).await.assert_ok();

    let response = shopper.get_json(route("shop.api.checkout.cart.index")).await;
    response
        .assert_ok()
        .assert_json_path("data.items_count", 1)
        .assert_json_path("data.items_qty", 2)
        .assert_json_path("data.is_guest", !signed_in);

    assert_price(200.0, number_at(&response, "data.sub_total"), None);
    assert_price(200.0, number_at(&response, "data.grand_total"), None);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_display_the_cart_with_its_totals__dataset_guest(app: Application) -> laravel::Result<()> {
    displays_the_cart_with_its_totals(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_display_the_cart_with_its_totals__dataset_signed_in_customer(app: Application) -> laravel::Result<()> {
    displays_the_cart_with_its_totals(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_answer_with_no_cart_when_nothing_has_been_added_yet(app: Application) -> laravel::Result<()> {
    Shopper::new(&app)
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data", Value::Null);
    Ok(())
}

// Add To Cart

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_product_id_is_not_provided_on_add_to_cart(
    app: Application,
) -> laravel::Result<()> {
    Shopper::new(&app)
        .post_json(route("shop.api.checkout.cart.store"), json!({ "quantity": 1 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["product_id"]);
    Ok(())
}

/// `it('should add a simple product to the cart')`, for one row of the `shoppers` dataset.
async fn adds_a_simple_product(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper
        .add_product_to_cart(product.id, 1, json!({}))
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.cart.item-add-to-cart", &[]))
        .assert_json_path("data.items_count", 1)
        .assert_json_path("data.items.0.type", "simple")
        .assert_json_path("data.is_guest", !signed_in);

    shopper.assert_cart_has_product(product.id, 1).await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_simple_product_to_the_cart__dataset_guest(app: Application) -> laravel::Result<()> {
    adds_a_simple_product(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_simple_product_to_the_cart__dataset_signed_in_customer(app: Application) -> laravel::Result<()> {
    adds_a_simple_product(&app, true).await
}

/// `it('should add a virtual product to the cart')`, for one row of the `shoppers` dataset.
async fn adds_a_virtual_product(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_virtual_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper
        .add_product_to_cart(product.id, 1, json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.items.0.type", "virtual")
        .assert_json_path("data.have_stockable_items", false);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_virtual_product_to_the_cart__dataset_guest(app: Application) -> laravel::Result<()> {
    adds_a_virtual_product(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_virtual_product_to_the_cart__dataset_signed_in_customer(app: Application) -> laravel::Result<()> {
    adds_a_virtual_product(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_merge_a_product_added_twice_into_a_single_cart_line(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await.assert_ok();

    shopper
        .add_product_to_cart(product.id, 2, json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.items_count", 1)
        .assert_json_path("data.items_qty", 3);

    shopper.assert_cart_has_product(product.id, 3).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_add_an_inactive_product_to_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let channel_code = core::load().await?.current_channel_code().map(str::to_owned);

    let product = create_simple_product(json!({
        "status": { "boolean_value": false, "channel": channel_code },
    }))
    .await?;

    shopper
        .add_product_to_cart(product.id, 1, json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("shop::app.checkout.cart.inactive-add", &[]));

    app.assert_database_missing("cart_items", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_add_more_of_a_product_than_is_in_stock(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = set_product_stock(&create_simple_product(json!({})).await?, 2).await?;

    shopper
        .add_product_to_cart(product.id, 5, json!({}))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("product::app.checkout.cart.inventory-warning", &[]));

    app.assert_database_missing("cart_items", json!({ "product_id": product.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_start_an_isolated_buy_now_cart_and_mirror_the_item_into_the_basket(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let response = shopper
        .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
        .await;
    response.assert_ok();

    let buy_now_cart_id = id_at(&response, "data.id");

    response.assert_json_path("data.items_count", 1);

    let redirect = response.json()["redirect"].as_str().unwrap_or_default().to_owned();
    let redirect_token = query_param(&redirect, "buy_now");

    assert!(redirect.starts_with(&route("shop.checkout.onepage.index")));
    assert_ne!(redirect_token, Some(buy_now_cart_id.to_string()));
    assert_eq!(
        shopper.parse_buy_now_token(redirect_token.as_deref()),
        Some(buy_now_cart_id)
    );

    assert_ne!(buy_now_cart_id, basket_cart_id);

    app.assert_database_has(
        "cart",
        json!({ "id": buy_now_cart_id, "is_buy_now": true, "is_active": false }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": buy_now_cart_id, "product_id": second.id }),
    )
    .await;

    app.assert_database_missing(
        "cart_items",
        json!({ "cart_id": buy_now_cart_id, "product_id": first.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": second.id }),
    )
    .await;

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 2);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_hand_the_basket_back_when_a_buy_now_add_fails(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let basket_product = create_simple_product(json!({})).await?;

    let out_of_stock = set_product_stock(&create_simple_product(json!({})).await?, 0).await?;

    let basket_cart_id = id_at(
        &shopper.add_product_to_cart(basket_product.id, 1, json!({})).await,
        "data.id",
    );

    shopper
        .add_product_to_cart(out_of_stock.id, 1, json!({ "is_buy_now": 1 }))
        .await
        .assert_bad_request()
        .assert_json_path("message", trans("product::app.checkout.cart.inventory-warning", &[]));

    app.assert_database_has("cart", json!({ "id": basket_cart_id, "is_active": true }))
        .await;

    app.assert_database_missing("cart_items", json!({ "product_id": out_of_stock.id }))
        .await;

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 1);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_every_buy_now_cart_independent_of_the_others(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let third = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let buy_now_one = id_at(
        &shopper
            .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    let buy_now_two = id_at(
        &shopper
            .add_product_to_cart(third.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    assert_ne!(buy_now_one, buy_now_two);

    app.assert_database_has("cart_items", json!({ "cart_id": buy_now_one, "product_id": second.id }))
        .await;

    app.assert_database_has("cart_items", json!({ "cart_id": buy_now_two, "product_id": third.id }))
        .await;

    app.assert_database_missing("cart_items", json!({ "cart_id": buy_now_one, "product_id": third.id }))
        .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": second.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": third.id }),
    )
    .await;

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 3);
    Ok(())
}

// Buy Now Runs On Its Own Cart

#[laravel::test(app = crate::support::payments::app)]
async fn should_place_a_buy_now_order_on_its_own_cart_and_leave_the_basket(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    complete_checkout_steps(&shopper, Some(&shopper.buy_now_token(buy_now_cart_id)?)).await;

    shopper
        .assert_order_placed(
            &shopper
                .confirm(json!({ "buy_now": shopper.buy_now_token(buy_now_cart_id)? }))
                .await,
        )
        .await?;

    app.assert_database_has("order_items", json!({ "product_id": second.id }))
        .await;

    app.assert_database_missing("order_items", json!({ "product_id": first.id }))
        .await;

    shopper.forget_resolved_cart();

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 1);

    app.assert_database_has("cart", json!({ "id": basket_cart_id, "is_active": true }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_only_the_ordered_variant_from_the_basket_when_a_configurable_buy_now_is_completed(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_configurable_product(&[1000.0, 1200.0]).await?;

    let basket_variant = &product.variants[0];

    let buy_now_variant = &product.variants[1];

    let basket_cart_id = id_at(
        &shopper
            .add_product_to_cart(
                product.id,
                1,
                json!({ "selected_configurable_option": basket_variant.id }),
            )
            .await,
        "data.id",
    );

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(
                product.id,
                1,
                json!({
                    "selected_configurable_option": buy_now_variant.id,
                    "is_buy_now": 1,
                }),
            )
            .await,
        "data.id",
    );

    complete_checkout_steps(&shopper, Some(&shopper.buy_now_token(buy_now_cart_id)?)).await;

    shopper
        .assert_order_placed(
            &shopper
                .confirm(json!({ "buy_now": shopper.buy_now_token(buy_now_cart_id)? }))
                .await,
        )
        .await?;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": basket_variant.id }),
    )
    .await;

    app.assert_database_missing(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": buy_now_variant.id }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_not_place_a_second_order_when_a_completed_buy_now_checkout_is_replayed(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    shopper
        .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
        .await;

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(
                create_simple_product(json!({})).await?.id,
                1,
                json!({ "is_buy_now": 1 }),
            )
            .await,
        "data.id",
    );

    complete_checkout_steps(&shopper, Some(&shopper.buy_now_token(buy_now_cart_id)?)).await;

    shopper
        .assert_order_placed(
            &shopper
                .confirm(json!({ "buy_now": shopper.buy_now_token(buy_now_cart_id)? }))
                .await,
        )
        .await?;

    shopper
        .confirm(json!({ "buy_now": shopper.buy_now_token(buy_now_cart_id)? }))
        .await
        .assert_ok();

    assert_eq!(
        Order::query()
            .filter(Order::cart_id.eq(buy_now_cart_id as i32))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_completed_buy_now_back_to_its_order_instead_of_reopening_the_checkout(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[("sales.checkout.shopping_cart.cart_page", json!(1))]).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
        .await;

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(
                create_simple_product(json!({})).await?.id,
                1,
                json!({ "is_buy_now": 1 }),
            )
            .await,
        "data.id",
    );

    let token = shopper.buy_now_token(buy_now_cart_id)?;

    complete_checkout_steps(&shopper, Some(&token)).await;

    shopper
        .assert_order_placed(&shopper.confirm(json!({ "buy_now": token })).await)
        .await?;

    shopper.forget_resolved_cart();

    shopper
        .send(shopper.get(buy_now_url("shop.checkout.onepage.index", &token)))
        .await
        .assert_redirect_to(route("shop.checkout.onepage.success"));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_show_the_buy_now_cart_on_the_checkout_summary_while_the_basket_stays_its_own(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    shopper
        .get_json(buy_now_url(
            "shop.checkout.onepage.summary",
            &shopper.buy_now_token(buy_now_cart_id)?,
        ))
        .await
        .assert_ok()
        .assert_json_path("data.id", buy_now_cart_id)
        .assert_json_path("data.items_count", 1);

    shopper.forget_resolved_cart();

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 2);

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": second.id }),
    )
    .await;

    app.assert_database_has("cart", json!({ "id": basket_cart_id, "is_active": true }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_drop_a_coupon_the_merged_cart_no_longer_qualifies_for(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let first = create_simple_product(json!({ "price": { "float_value": 500 } })).await?;

    let second = create_simple_product(json!({ "price": { "float_value": 500 } })).await?;

    create_coupon_cart_rule(
        "GUESTONLY",
        json!({ "action_type": "by_fixed", "discount_amount": 50 }),
        &[1],
    )
    .await?;

    shopper.add_product_to_cart(first.id, 1, json!({})).await;

    shopper.apply_coupon("GUESTONLY").await.assert_ok();

    let customer = customer_with_password("secret-password").await?;

    create!(Cart::factory() {
        customer_id: customer.id,
        is_guest: false,
        is_active: true,
    })
    .await?;

    shopper.add_product_to_cart(second.id, 1, json!({})).await;

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    let response = shopper.get_json(route("shop.api.checkout.cart.index")).await;
    response.assert_ok();

    assert!(response.json()["data"]["coupon_code"].is_null());

    shopper.assert_cart_discount(&response, 0.0);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_the_buy_now_in_the_sign_in_redirect_when_guest_checkout_is_off(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[("sales.checkout.shopping_cart.cart_page", json!(1))]).await?;

    set_config(&[("sales.checkout.shopping_cart.allow_guest_checkout", json!(0))]).await?;

    shopper
        .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
        .await;

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(
                create_simple_product(json!({})).await?.id,
                1,
                json!({ "is_buy_now": 1 }),
            )
            .await,
        "data.id",
    );

    let token = shopper.buy_now_token(buy_now_cart_id)?;

    shopper
        .send(shopper.get(buy_now_url("shop.checkout.onepage.index", &token)))
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("shop.url.intended", buy_now_url("shop.checkout.onepage.index", &token));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_carry_the_basket_and_the_buy_now_cart_to_a_guest_who_signs_in(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_with_password("secret-password").await?;

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    complete_checkout_steps(&shopper, Some(&shopper.buy_now_token(buy_now_cart_id)?)).await;

    shopper
        .assert_order_placed(
            &shopper
                .confirm(json!({ "buy_now": shopper.buy_now_token(buy_now_cart_id)? }))
                .await,
        )
        .await?;

    app.assert_database_has("order_items", json!({ "product_id": second.id }))
        .await;

    app.assert_database_missing("order_items", json!({ "product_id": first.id }))
        .await;

    shopper.forget_resolved_cart();

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 1);

    app.assert_database_has(
        "cart",
        json!({ "id": basket_cart_id, "is_active": true, "customer_id": customer.id }),
    )
    .await;

    app.assert_database_has(
        "cart",
        json!({ "id": buy_now_cart_id, "is_buy_now": true, "customer_id": customer.id }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_an_unfinished_buy_now_in_the_basket_across_a_logout_and_a_login(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let customer = customer_with_password("secret-password").await?;

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    let basket_cart_id = id_at(&shopper.add_product_to_cart(first.id, 1, json!({})).await, "data.id");

    let buy_now_cart_id = id_at(
        &shopper
            .add_product_to_cart(second.id, 1, json!({ "is_buy_now": 1 }))
            .await,
        "data.id",
    );

    shopper
        .send(shopper.delete(route("shop.customer.session.destroy")))
        .await
        .assert_redirect();

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.id", basket_cart_id)
        .assert_json_path("data.items_count", 2);

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": first.id }),
    )
    .await;

    app.assert_database_has(
        "cart_items",
        json!({ "cart_id": basket_cart_id, "product_id": second.id }),
    )
    .await;

    app.assert_database_has("cart", json!({ "id": buy_now_cart_id, "is_buy_now": true }))
        .await;
    Ok(())
}

// Update Quantities

/// `it('should update the quantity of a cart item')`, for one row of the `shoppers` dataset.
async fn updates_the_quantity(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    let response = shopper.update_cart_item(cart_item_id, 3).await;
    response
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.cart.index.quantity-update", &[]))
        .assert_json_path("data.items_qty", 3);

    assert_price(300.0, number_at(&response, "data.grand_total"), None);

    app.assert_database_has("cart_items", json!({ "id": cart_item_id, "quantity": 3 }))
        .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_update_the_quantity_of_a_cart_item__dataset_guest(app: Application) -> laravel::Result<()> {
    updates_the_quantity(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_update_the_quantity_of_a_cart_item__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    updates_the_quantity(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_the_cart_item_when_its_quantity_is_set_to_zero(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .update_cart_item(cart_item_id, 0)
        .await
        .assert_ok()
        .assert_json_path("data.message", trans("shop::app.checkout.cart.illegal", &[]));

    app.assert_database_missing("cart_items", json!({ "id": cart_item_id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_quantity_beyond_the_stock_and_keep_the_current_one(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = set_product_stock(&create_simple_product(json!({})).await?, 3).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .update_cart_item(cart_item_id, 5)
        .await
        .assert_ok()
        .assert_json_path("data.message", trans("shop::app.checkout.cart.inventory-warning", &[]));

    app.assert_database_has("cart_items", json!({ "id": cart_item_id, "quantity": 1 }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_ignore_a_quantity_update_aimed_at_an_item_of_another_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let other_cart = Cart::factory().create().await?;

    let name = product.attribute_value("name").await?;

    let other_item = create!(CartItem::factory().adjust_product() {
        cart_id: other_cart.id,
        product_id: product.id,
        sku: Some(product.sku.clone()),
        name: name.as_str().map(str::to_owned),
        r#type: Some("simple".to_owned()),
        quantity: 1u32,
    })
    .await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper.update_cart_item(other_item.id, 5).await.assert_ok();

    app.assert_database_has("cart_items", json!({ "id": other_item.id, "quantity": 1 }))
        .await;
    Ok(())
}

// Remove Items

/// `it('should fail validation when the cart item id is missing or unknown on remove')`, for one
/// row of its dataset.
async fn fails_validation_on_remove(app: &Application, cart_item_id: Option<u32>) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .delete_json(
            route("shop.api.checkout.cart.destroy"),
            match cart_item_id {
                Some(id) => json!({ "cart_item_id": id }),
                None => json!({}),
            },
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["cart_item_id"]);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_cart_item_id_is_missing_or_unknown_on_remove__dataset_missing_id(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_on_remove(&app, None).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_cart_item_id_is_missing_or_unknown_on_remove__dataset_unknown_id(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_on_remove(&app, Some(999_999_999)).await
}

/// `it('should remove a product from the cart')`, for one row of the `shoppers` dataset.
async fn removes_a_product(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .remove_cart_item(cart_item_id)
        .await
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.cart.success-remove", &[]));

    app.assert_database_missing("cart_items", json!({ "id": cart_item_id }))
        .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_a_product_from_the_cart__dataset_guest(app: Application) -> laravel::Result<()> {
    removes_a_product(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_a_product_from_the_cart__dataset_signed_in_customer(app: Application) -> laravel::Result<()> {
    removes_a_product(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_take_the_cart_away_with_the_last_item_removed_from_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    let cart_id = CartItem::query().find_or_fail(cart_item_id).await?.cart_id;

    shopper
        .remove_cart_item(cart_item_id)
        .await
        .assert_ok()
        .assert_json_path("data", Value::Null);

    app.assert_database_missing("cart_items", json!({ "id": cart_item_id }))
        .await;

    app.assert_database_missing("cart", json!({ "id": cart_id })).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_only_the_chosen_product_when_the_cart_holds_two(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let kept = create_simple_product(json!({})).await?;

    let removed = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(kept.id, 1, json!({})).await;

    let cart_id = id_at(&shopper.add_product_to_cart(removed.id, 1, json!({})).await, "data.id");

    let removed_item = CartItem::query()
        .filter(CartItem::cart_id.eq(cart_id))
        .filter(CartItem::product_id.eq(removed.id))
        .first_or_fail()
        .await?;

    shopper
        .remove_cart_item(removed_item.id)
        .await
        .assert_ok()
        .assert_json_path("data.items_count", 1);

    app.assert_database_missing("cart_items", json!({ "id": removed_item.id }))
        .await;

    shopper.assert_cart_has_product(kept.id, 1).await;
    Ok(())
}

/// `it('should remove the selected products from the cart')`, for one row of the `shoppers`
/// dataset.
async fn removes_the_selected_products(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let first = create_simple_product(json!({})).await?;

    let second = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper.add_product_to_cart(first.id, 1, json!({})).await;

    let response = shopper.add_product_to_cart(second.id, 1, json!({})).await;

    let item_ids: Vec<Value> = response.json()["data"]["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|item| item["id"].clone())
        .collect();

    shopper
        .delete_json(
            route("shop.api.checkout.cart.destroy_selected"),
            json!({ "ids": item_ids }),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("shop::app.checkout.cart.index.remove-selected-success", &[]),
        );

    for item_id in item_ids {
        app.assert_database_missing("cart_items", json!({ "id": item_id }))
            .await;
    }
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_the_selected_products_from_the_cart__dataset_guest(app: Application) -> laravel::Result<()> {
    removes_the_selected_products(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_the_selected_products_from_the_cart__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    removes_the_selected_products(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_reject_a_selection_that_names_the_same_item_twice(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .delete_json(
            route("shop.api.checkout.cart.destroy_selected"),
            json!({ "ids": [item_id, item_id] }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["ids.0"]);

    app.assert_database_has("cart_items", json!({ "id": item_id })).await;
    Ok(())
}

/// `it('should reject a selection that names no item to remove')`, for one row of its dataset.
async fn rejects_a_selection_naming_no_item(app: &Application, ids: Value) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .delete_json(route("shop.api.checkout.cart.destroy_selected"), ids)
        .await
        .assert_unprocessable()
        .assert_invalid(&["ids"]);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reject_a_selection_that_names_no_item_to_remove__dataset_no_ids_at_all(
    app: Application,
) -> laravel::Result<()> {
    rejects_a_selection_naming_no_item(&app, json!([])).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reject_a_selection_that_names_no_item_to_remove__dataset_an_empty_selection(
    app: Application,
) -> laravel::Result<()> {
    rejects_a_selection_naming_no_item(&app, json!({ "ids": [] })).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reject_a_selection_that_names_no_item_to_remove__dataset_a_selection_that_is_not_a_list(
    app: Application,
) -> laravel::Result<()> {
    rejects_a_selection_naming_no_item(&app, json!({ "ids": "all" })).await
}

// Move To Wishlist

#[laravel::test(app = crate::support::payments::app)]
async fn should_move_a_cart_item_to_the_wishlist_of_the_customer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    shopper
        .post_json(
            route("shop.api.checkout.cart.move_to_wishlist"),
            json!({ "ids": [cart_item_id], "qty": [1] }),
        )
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("shop::app.checkout.cart.index.move-to-wishlist-success", &[]),
        );

    app.assert_database_has(
        "wishlist_items",
        json!({ "customer_id": customer.id, "product_id": product.id }),
    )
    .await;

    app.assert_database_missing("cart_items", json!({ "id": cart_item_id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_take_the_cart_away_with_the_last_item_moved_out_of_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.login_as_customer(None).await?;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(product.id, 1, json!({})).await,
        "data.items.0.id",
    );

    let cart_id = CartItem::query().find_or_fail(cart_item_id).await?.cart_id;

    shopper
        .post_json(
            route("shop.api.checkout.cart.move_to_wishlist"),
            json!({ "ids": [cart_item_id], "qty": [1] }),
        )
        .await
        .assert_ok()
        .assert_json_path("data", Value::Null);

    app.assert_database_missing("cart", json!({ "id": cart_id })).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_the_cart_and_its_other_items_when_one_of_several_is_moved_out(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let staying = create_simple_product(json!({})).await?;

    let moving = create_simple_product(json!({})).await?;

    shopper.login_as_customer(None).await?;

    shopper.add_product_to_cart(staying.id, 1, json!({})).await;

    let cart_item_id = id_at(
        &shopper.add_product_to_cart(moving.id, 1, json!({})).await,
        "data.items.0.id",
    );

    let cart_id = CartItem::query().find_or_fail(cart_item_id).await?.cart_id;

    shopper
        .post_json(
            route("shop.api.checkout.cart.move_to_wishlist"),
            json!({ "ids": [cart_item_id], "qty": [1] }),
        )
        .await
        .assert_ok();

    app.assert_database_has("cart", json!({ "id": cart_id })).await;

    assert_eq!(
        CartItem::query().filter(CartItem::cart_id.eq(cart_id)).count().await?,
        1
    );
    Ok(())
}

// Coupons

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_coupon_code_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .apply_coupon("NO-SUCH-COUPON")
        .await
        .assert_unprocessable()
        .assert_json_path("message", trans("shop::app.checkout.coupon.invalid", &[]))
        .assert_json_path("data.coupon_code", Value::Null);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_coupon_that_is_already_applied_to_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 500 } })).await?;

    create_coupon_cart_rule(
        "ONCE",
        json!({ "action_type": "by_fixed", "discount_amount": 50 }),
        &[1, 2, 3],
    )
    .await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper.apply_coupon("ONCE").await.assert_ok();

    shopper
        .apply_coupon("ONCE")
        .await
        .assert_unprocessable()
        .assert_json_path("message", trans("shop::app.checkout.coupon.already-applied", &[]));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_an_applied_coupon_and_its_discount_from_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 500 } })).await?;

    create_coupon_cart_rule(
        "DROPME",
        json!({ "action_type": "by_fixed", "discount_amount": 50 }),
        &[1, 2, 3],
    )
    .await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let applied = shopper.apply_coupon("DROPME").await;
    applied.assert_ok();
    shopper.assert_cart_discount(&applied, 50.0);

    let response = shopper
        .delete_json(route("shop.api.checkout.cart.coupon.remove"), json!({}))
        .await;
    response
        .assert_ok()
        .assert_json_path("message", trans("shop::app.checkout.coupon.remove", &[]))
        .assert_json_path("data.coupon_code", Value::Null);

    shopper.assert_cart_discount(&response, 0.0);

    shopper.assert_cart_grand_total(500.0).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_coupon_that_exists_while_its_cart_rule_is_switched_off(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 500 } })).await?;

    create_coupon_cart_rule("SWITCHED-OFF", json!({ "status": 0 }), &[1, 2, 3]).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .apply_coupon("SWITCHED-OFF")
        .await
        .assert_unprocessable()
        .assert_json_path("message", trans("shop::app.checkout.coupon.apply-issue", &[]))
        .assert_json_path("data.coupon_code", Value::Null);
    Ok(())
}

// Cart Merge On Login

#[laravel::test(app = crate::support::payments::app)]
async fn should_hand_the_guest_cart_to_the_customer_who_signs_in_without_a_cart_of_their_own(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    let customer = customer_with_password("secret-password").await?;

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    app.assert_database_has(
        "cart",
        json!({
            "id": cart_id,
            "customer_id": customer.id,
            "customer_email": customer.email,
            "is_guest": false,
        }),
    )
    .await;

    shopper.assert_cart_has_product(product.id, 1).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_merge_the_guest_cart_into_the_cart_the_customer_already_has(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let own_product = create_simple_product(json!({})).await?;

    let guest_product = create_simple_product(json!({})).await?;

    let customer = customer_with_password("secret-password").await?;

    let customer_cart = create!(Cart::factory() {
        customer_id: customer.id,
        customer_email: customer.email.clone(),
        is_guest: false,
        is_active: true,
    })
    .await?;

    let name = own_product.attribute_value("name").await?;

    create!(CartItem::factory().adjust_product() {
        cart_id: customer_cart.id,
        product_id: own_product.id,
        sku: Some(own_product.sku.clone()),
        name: name.as_str().map(str::to_owned),
        r#type: Some("simple".to_owned()),
        quantity: 1u32,
        additional: Some(json!({ "product_id": own_product.id, "quantity": 1 })),
    })
    .await?;

    let guest_cart_id = id_at(
        &shopper.add_product_to_cart(guest_product.id, 1, json!({})).await,
        "data.id",
    );

    sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password")
        .await
        .assert_redirect();

    for product in [&own_product, &guest_product] {
        app.assert_database_has(
            "cart_items",
            json!({ "cart_id": customer_cart.id, "product_id": product.id, "quantity": 1 }),
        )
        .await;
    }

    app.assert_database_missing("cart", json!({ "id": guest_cart_id }))
        .await;
    Ok(())
}

// Cross Sells And Shipping Estimate

#[laravel::test(app = crate::support::payments::app)]
async fn should_offer_the_cross_sell_products_of_the_items_in_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cross_sell = create_simple_product(json!({})).await?;

    db::table("product_cross_sells")
        .insert(values! { parent_id: product.id, child_id: cross_sell.id })
        .await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .get_json(route("shop.api.checkout.cart.cross_sell.index"))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", cross_sell.id);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_offer_nothing_to_cross_sell_without_a_cart(app: Application) -> laravel::Result<()> {
    Shopper::new(&app)
        .get_json(route("shop.api.checkout.cart.cross_sell.index"))
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_estimate_the_shipping_methods_for_a_destination_and_apply_the_chosen_one(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let response = shopper
        .post_json(
            route("shop.api.checkout.cart.estimate_shipping"),
            json!({
                "country": "US",
                "state": "CA",
                "postcode": "90001",
                "shipping_method": "free_free",
            }),
        )
        .await;
    response
        .assert_ok()
        .assert_json_path("data.cart.shipping_method", "free_free");

    let methods: Vec<Value> = values_of(&response.json()["data"]["shipping_methods"])
        .flat_map(|carrier| values_of(&carrier["rates"]).map(|rate| rate["method"].clone()))
        .collect();

    assert!(methods.contains(&json!("free_free")));
    Ok(())
}

/// The values of a JSON array or object, as a PHP collection iterates either.
fn values_of(value: &Value) -> Box<dyn Iterator<Item = &Value> + '_> {
    match value {
        Value::Array(values) => Box::new(values.iter()),
        Value::Object(values) => Box::new(values.values()),
        _ => Box::new(std::iter::empty()),
    }
}

#[laravel::test(app = crate::support::payments::app)]
async fn an_estimate_quotes_the_destination_without_committing_the_method(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    let estimate = shopper
        .post_json(
            route("shop.api.checkout.cart.estimate_shipping"),
            json!({
                "country": "US",
                "state": "CA",
                "postcode": "90001",
                "shipping_method": "flatrate_flatrate",
            }),
        )
        .await;
    estimate
        .assert_ok()
        .assert_json_path("data.cart.shipping_method", "flatrate_flatrate");

    estimate.assert_json_path("data.cart.shipping_amount", 10.0);
    app.assert_database_missing(
        "cart_shipping_rates",
        json!({ "cart_id": estimate.json()["data"]["cart"]["id"] }),
    )
    .await;
    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.shipping_method", json!(null))
        .assert_json_path("data.delivery_state", "awaiting_address")
        .assert_json_path("data.shipping_charge", json!(null));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_shipping_estimate_has_no_destination(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(route("shop.api.checkout.cart.estimate_shipping"), json!([]))
        .await
        .assert_unprocessable()
        .assert_invalid(&["country"])
        .assert_invalid(&["state"])
        .assert_invalid(&["postcode"]);
    Ok(())
}

// Tax

#[laravel::test(app = crate::support::payments::app)]
async fn should_add_the_tax_of_the_default_destination_to_a_product_in_the_cart(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[("sales.taxes.default_destination_calculation.country", json!("US"))]).await?;

    let product = taxed_product(1000.0, 10.0, "US").await?;

    let response = shopper.add_product_to_cart(product.id, 1, json!({})).await;
    response.assert_ok();

    assert_price(100.0, number_at(&response, "data.tax_total"), None);
    assert_price(1100.0, number_at(&response, "data.items.0.price_incl_tax"), None);
    assert_price(1100.0, number_at(&response, "data.grand_total"), None);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_calculate_tax_on_the_discounted_price_when_tax_is_applied_after_the_discount(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let response = taxed_cart_with_coupon(&shopper, 1000.0, "excluding_tax", "after_discount").await?;

    shopper.assert_cart_discount(&response, 100.0);

    assert_price(90.0, number_at(&response, "data.tax_total"), None);
    assert_price(990.0, number_at(&response, "data.grand_total"), None);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_calculate_tax_on_the_full_price_when_tax_is_applied_before_the_discount(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let response = taxed_cart_with_coupon(&shopper, 1000.0, "excluding_tax", "before_discount").await?;

    shopper.assert_cart_discount(&response, 100.0);

    assert_price(100.0, number_at(&response, "data.tax_total"), None);
    assert_price(1000.0, number_at(&response, "data.grand_total"), None);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_the_tax_inside_an_inclusive_price_whichever_way_the_discount_is_applied(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let response = taxed_cart_with_coupon(&shopper, 1100.0, "including_tax", "after_discount").await?;

    let sub_total_incl_tax = number_at(&response, "data.sub_total_incl_tax");

    let discount = number_at(&response, "data.discount_amount");

    assert!(discount > 0.0);
    assert_price(
        sub_total_incl_tax * 10.0 / 110.0,
        number_at(&response, "data.tax_total"),
        None,
    );
    assert_price(
        sub_total_incl_tax - discount,
        number_at(&response, "data.grand_total"),
        None,
    );
    Ok(())
}

/// A seller who owes tax only on what the buyer pays, as EU VAT works, counts it after the discount.
#[laravel::test(app = crate::support::payments::app)]
async fn should_reduce_the_tax_inside_an_inclusive_price_by_the_discount_when_set_to(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    set_config(&[("sales.taxes.calculation.discount_reduces_included_tax", json!("1"))]).await?;

    let response = taxed_cart_with_coupon(&shopper, 1100.0, "including_tax", "after_discount").await?;

    assert_price(110.0, number_at(&response, "data.discount_amount"), None);
    assert_price(90.0, number_at(&response, "data.tax_total"), None);
    assert_price(1100.0, number_at(&response, "data.sub_total_incl_tax"), None);
    assert_price(990.0, number_at(&response, "data.grand_total"), None);
    Ok(())
}
