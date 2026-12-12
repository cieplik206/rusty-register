//! Port of `packages/Webkul/Shop/tests/Feature/Checkout/CheckoutTest.php`.

use std::collections::BTreeMap;

use app::models::checkout::{Cart, CartAddress};
use app::models::customer::Customer;
use app::models::product::{Product, ProductInventory, ProductOrderedInventory};
use app::models::sales::{Order, OrderItem};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{
    assert_only_json_validation_errors, customer_with_password, dec, float, id_at, sign_in_through_the_form, truthy,
};
use crate::support::product::{
    create_configurable_product, create_downloadable_product, create_product_of_type, create_simple_product,
    create_virtual_product, set_product_stock,
};
use crate::support::shop::{Shopper, data_get};
use crate::support::{assert_customer_authenticated_as, assert_price, merge, route, set_config};

/// `allowGuestCheckout($allowed)`: guest checkout switched on or off for the storefront.
async fn allow_guest_checkout(allowed: bool) -> laravel::Result<()> {
    set_config(&[(
        "sales.checkout.shopping_cart.allow_guest_checkout",
        json!(if allowed { "1" } else { "0" }),
    )])
    .await
}

/// `reservedQuantitiesFor($order)`: the quantity reserved in the order's channel against every
/// stock-holding item it will ship, keyed by sku. A composite item's stock sits on its children,
/// so only the leaves count.
async fn reserved_quantities_for(order: &Order) -> laravel::Result<BTreeMap<String, i64>> {
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::id)
        .get()
        .await?;

    let mut reserved = BTreeMap::new();

    for item in items {
        let has_children = OrderItem::query()
            .filter(OrderItem::parent_id.eq(item.id))
            .count()
            .await?
            > 0;
        if has_children {
            continue;
        }

        let Some(product_id) = item.product_id else {
            continue;
        };
        let Some(product) = Product::query().find(product_id).await? else {
            continue;
        };

        let manages_stock = truthy(&product.attribute_value("manage_stock").await?);
        let has_inventories = ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product.id))
            .count()
            .await?
            > 0;
        if !manages_stock || !has_inventories {
            continue;
        }

        let qty: i64 = ProductOrderedInventory::query()
            .filter(ProductOrderedInventory::product_id.eq(product_id))
            .filter(ProductOrderedInventory::channel_id.eq(order.channel_id.unwrap_or_default()))
            .pluck(ProductOrderedInventory::qty)
            .await?
            .into_iter()
            .map(i64::from)
            .sum();

        reserved.insert(item.sku.clone().unwrap_or_default(), qty);
    }

    Ok(reserved)
}

fn with_shipping(address: Value) -> Value {
    merge(address, json!({ "use_for_shipping": true }))
}

// Address Validation

/// `it('should fail validation when the billing address is empty')`, for one row of the
/// `shoppers` dataset.
async fn fails_validation_for_an_empty_billing_address(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": [], "shipping": [] }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["billing.first_name"])
        .assert_invalid(&["billing.last_name"])
        .assert_invalid(&["billing.email"])
        .assert_invalid(&["billing.address"])
        .assert_invalid(&["billing.city"])
        .assert_invalid(&["billing.phone"]);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_billing_address_is_empty__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_for_an_empty_billing_address(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_billing_address_is_empty__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_for_an_empty_billing_address(&app, true).await
}

/// `it('should still demand a shipping address when the cart holds a stockable item')`, for one
/// row of the `shoppers` dataset.
async fn demands_a_shipping_address(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": shopper.storefront_address(json!({ "use_for_shipping": false })) }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["shipping.first_name"])
        .assert_invalid(&["shipping.address"]);

    app.assert_database_missing("addresses", json!({ "cart_id": cart_id }))
        .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_still_demand_a_shipping_address_when_the_cart_holds_a_stockable_item__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    demands_a_shipping_address(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_still_demand_a_shipping_address_when_the_cart_holds_a_stockable_item__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    demands_a_shipping_address(&app, true).await
}

/// `it('should refuse address fields longer than the address columns hold')`, for one row of the
/// `shoppers` dataset.
async fn refuses_overlong_address_fields(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    let response = shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": shopper.storefront_address(json!({
                    "first_name": "a".repeat(256),
                    "address": ["b".repeat(200), "c".repeat(60)],
                    "use_for_shipping": true,
                })),
            }),
        )
        .await;
    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &["billing.first_name", "billing.address"]);

    app.assert_database_missing("addresses", json!({ "cart_id": cart_id }))
        .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_address_fields_longer_than_the_address_columns_hold__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    refuses_overlong_address_fields(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_address_fields_longer_than_the_address_columns_hold__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    refuses_overlong_address_fields(&app, true).await
}

// Store Address

/// `it('should copy the billing address to the shipping address when use_for_shipping is on')`,
/// for one row of the `shoppers` dataset.
async fn copies_the_billing_address(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    let address = shopper.storefront_address(json!({}));

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(address.clone()) }),
        )
        .await
        .assert_ok()
        .assert_json_path("redirect", false)
        .assert_json_structure(json!({ "data": ["shippingMethods"] }));

    for address_type in [CartAddress::ADDRESS_TYPE_BILLING, CartAddress::ADDRESS_TYPE_SHIPPING] {
        app.assert_database_has(
            "addresses",
            json!({
                "cart_id": cart_id,
                "address_type": address_type,
                "first_name": address["first_name"],
                "city": address["city"],
            }),
        )
        .await;
    }
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_copy_the_billing_address_to_the_shipping_address_when_use_for_shipping_is_on__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    copies_the_billing_address(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_copy_the_billing_address_to_the_shipping_address_when_use_for_shipping_is_on__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    copies_the_billing_address(&app, true).await
}

/// `it('should store separate billing and shipping addresses')`, for one row of the `shoppers`
/// dataset.
async fn stores_separate_addresses(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    let billing = shopper.storefront_address(json!({ "use_for_shipping": false }));

    let shipping = shopper.storefront_address(json!({}));

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": billing, "shipping": shipping }),
        )
        .await
        .assert_ok()
        .assert_json_path("redirect", false);

    app.assert_database_has(
        "addresses",
        json!({
            "cart_id": cart_id,
            "address_type": CartAddress::ADDRESS_TYPE_BILLING,
            "first_name": billing["first_name"],
        }),
    )
    .await;

    app.assert_database_has(
        "addresses",
        json!({
            "cart_id": cart_id,
            "address_type": CartAddress::ADDRESS_TYPE_SHIPPING,
            "first_name": shipping["first_name"],
        }),
    )
    .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_separate_billing_and_shipping_addresses__dataset_guest(app: Application) -> laravel::Result<()> {
    stores_separate_addresses(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_separate_billing_and_shipping_addresses__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    stores_separate_addresses(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_take_the_guest_details_for_the_cart_from_the_billing_address(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    let address = shopper.storefront_address(json!({}));

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(address.clone()) }),
        )
        .await
        .assert_ok();

    app.assert_database_has(
        "cart",
        json!({
            "id": cart_id,
            "customer_email": address["email"],
            "customer_first_name": address["first_name"],
            "customer_last_name": address["last_name"],
        }),
    )
    .await;
    Ok(())
}

/// `it('should store only a billing address for a non-stockable cart and offer the payment
/// methods')`, for one row of the `shoppers` dataset.
async fn stores_only_a_billing_address(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_virtual_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": shopper.storefront_address(json!({ "use_for_shipping": false })) }),
        )
        .await
        .assert_ok()
        .assert_json_path("redirect", false)
        .assert_json_structure(json!({ "data": ["payment_methods"] }));

    app.assert_database_has(
        "addresses",
        json!({ "cart_id": cart_id, "address_type": CartAddress::ADDRESS_TYPE_BILLING }),
    )
    .await;

    app.assert_database_missing(
        "addresses",
        json!({ "cart_id": cart_id, "address_type": CartAddress::ADDRESS_TYPE_SHIPPING }),
    )
    .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_only_a_billing_address_for_a_non_stockable_cart_and_offer_the_payment_methods__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    stores_only_a_billing_address(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_only_a_billing_address_for_a_non_stockable_cart_and_offer_the_payment_methods__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    stores_only_a_billing_address(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_guest_to_sign_in_from_the_address_step_when_the_cart_holds_a_product_that_needs_an_account(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "guest_checkout": { "boolean_value": false } })).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.customer.session.index"))
        .assert_session_has("shop.url.intended", route("shop.checkout.onepage.index"));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_guest_to_sign_in_from_the_address_step_when_the_cart_row_has_gone_since_checkout_loaded(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    Cart::query().filter(Cart::id.eq(cart_id)).delete().await?;

    shopper.forget_resolved_cart();

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.customer.session.index"));
    Ok(())
}

// Shipping Method

/// `it('should fail validation when the shipping method is not provided')`, for one row of the
/// `shoppers` dataset.
async fn fails_validation_without_a_shipping_method(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(route("shop.checkout.onepage.shipping_methods.store"), json!([]))
        .await
        .assert_unprocessable()
        .assert_invalid(&["shipping_method"]);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_shipping_method_is_not_provided__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_without_a_shipping_method(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_shipping_method_is_not_provided__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    fails_validation_without_a_shipping_method(&app, true).await
}

/// `it('should store the shipping method and offer the payment methods')`, for one row of the
/// `shoppers` dataset.
async fn stores_the_shipping_method(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await
        .assert_ok()
        .assert_json_structure(json!(["payment_methods"]));

    app.assert_database_has("cart", json!({ "id": cart_id, "shipping_method": "free_free" }))
        .await;

    app.assert_database_has(
        "cart_shipping_rates",
        json!({ "cart_id": cart_id, "method": "free_free" }),
    )
    .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_the_shipping_method_and_offer_the_payment_methods__dataset_guest(
    app: Application,
) -> laravel::Result<()> {
    stores_the_shipping_method(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_the_shipping_method_and_offer_the_payment_methods__dataset_signed_in_customer(
    app: Application,
) -> laravel::Result<()> {
    stores_the_shipping_method(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_shipping_method_the_store_does_not_offer(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "courier_overnight" }),
        )
        .await
        .assert_forbidden()
        .assert_json_path("redirect_url", route("shop.checkout.cart.index"));

    app.assert_database_has("cart", json!({ "id": cart_id, "shipping_method": null }))
        .await;
    Ok(())
}

// Payment Method

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_payment_method_is_not_provided(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(route("shop.checkout.onepage.payment_methods.store"), json!([]))
        .await
        .assert_unprocessable()
        .assert_invalid(&["payment"]);
    Ok(())
}

/// `it('should store the payment method')`, for one row of the `shoppers` dataset.
async fn stores_the_payment_method(app: &Application, signed_in: bool) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_simple_product(json!({})).await?;

    if signed_in {
        shopper.login_as_customer(None).await?;
    }

    let cart_id = shopper
        .prepare_cart_for_checkout(product.id, json!({}), "free_free", None, 1)
        .await?;

    shopper
        .get_json(route("shop.api.checkout.cart.index"))
        .await
        .assert_ok()
        .assert_json_path("data.payment_method", "cashondelivery");

    app.assert_database_has(
        "cart_payment",
        json!({ "cart_id": cart_id, "method": "cashondelivery" }),
    )
    .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_the_payment_method__dataset_guest(app: Application) -> laravel::Result<()> {
    stores_the_payment_method(&app, false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_store_the_payment_method__dataset_signed_in_customer(app: Application) -> laravel::Result<()> {
    stores_the_payment_method(&app, true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_payment_method_that_is_not_available_for_the_cart(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let cart_id = id_at(&shopper.add_product_to_cart(product.id, 1, json!({})).await, "data.id");

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": "unknown_gateway" } }),
        )
        .await
        .assert_forbidden()
        .assert_json_path("redirect_url", route("shop.checkout.cart.index"));

    app.assert_database_missing("cart_payment", json!({ "cart_id": cart_id }))
        .await;
    Ok(())
}

// Place Order

#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_guest_with_the_billing_address_as_the_customer_details(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let address = shopper.storefront_address(json!({}));

    let order = shopper
        .assert_order_placed(&shopper.place_order(product.id, address.clone()).await?)
        .await?;

    assert_eq!(order.is_guest, Some(true));
    assert_eq!(order.customer_id, None);
    assert_eq!(order.customer_email.as_deref(), address["email"].as_str());
    assert_eq!(order.customer_first_name.as_deref(), address["first_name"].as_str());
    assert_price(100.0, order.grand_total.as_ref().map(dec).unwrap_or_default(), None);

    app.assert_database_has(
        "order_items",
        json!({ "order_id": order.id, "product_id": product.id, "qty_ordered": 1 }),
    )
    .await;

    app.assert_database_has(
        "product_ordered_inventories",
        json!({ "product_id": product.id, "channel_id": order.channel_id, "qty": 1 }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_signed_in_customer_and_attach_it_to_the_account(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper.login_as_customer(None).await?;

    let order = shopper
        .assert_order_placed(&shopper.place_order(product.id, json!({})).await?)
        .await?;

    assert_eq!(order.is_guest, Some(false));
    assert_eq!(order.customer_id, Some(customer.id));
    assert_eq!(order.customer_email, customer.email);

    assert_eq!(
        Order::query()
            .filter(Order::customer_id.eq(customer.id))
            .pluck(Order::id)
            .await?,
        vec![order.id]
    );
    Ok(())
}

/// `it('should place an order for a product of every type')`, for one row of the
/// `product types` dataset.
async fn places_an_order_for_a_product_of_type(app: &Application, r#type: &str) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_product_of_type(r#type).await?;

    shopper.login_as_customer(None).await?;

    let cart_id = shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", None, 1)
        .await?;

    let grand_total = float(&data_get(
        &shopper.get_json(route("shop.api.checkout.cart.index")).await.json(),
        "data.grand_total",
    ));

    let order = shopper
        .assert_order_placed(
            &shopper
                .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
                .await,
        )
        .await?;

    assert_eq!(order.cart_id, Some(cart_id as i32));
    assert_price(
        grand_total,
        order.grand_total.as_ref().map(dec).unwrap_or_default(),
        None,
    );
    assert!(
        OrderItem::query()
            .filter(OrderItem::order_id.eq(order.id))
            .filter(OrderItem::parent_id.is_null())
            .count()
            .await?
            > 0
    );
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_simple(app: Application) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "simple").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_virtual(app: Application) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "virtual").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_downloadable(
    app: Application,
) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "downloadable").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_configurable(
    app: Application,
) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "configurable").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_grouped(app: Application) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "grouped").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_place_an_order_for_a_product_of_every_type__dataset_bundle(app: Application) -> laravel::Result<()> {
    places_an_order_for_a_product_of_type(&app, "bundle").await
}

/// `it('should reserve stock against every product an order of any type will ship')`, for one
/// row of the `stockable product types` dataset.
async fn reserves_stock_for_a_product_of_type(app: &Application, r#type: &str) -> laravel::Result<()> {
    let shopper = Shopper::new(app);

    let product = create_product_of_type(r#type).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", None, 1)
        .await?;

    let order = shopper
        .assert_order_placed(
            &shopper
                .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
                .await,
        )
        .await?;

    let reserved = reserved_quantities_for(&order).await?;

    assert!(!reserved.is_empty());
    assert_eq!(
        reserved.into_iter().filter(|(_, qty)| *qty < 1).collect::<Vec<_>>(),
        Vec::new()
    );
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reserve_stock_against_every_product_an_order_of_any_type_will_ship__dataset_simple(
    app: Application,
) -> laravel::Result<()> {
    reserves_stock_for_a_product_of_type(&app, "simple").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reserve_stock_against_every_product_an_order_of_any_type_will_ship__dataset_configurable(
    app: Application,
) -> laravel::Result<()> {
    reserves_stock_for_a_product_of_type(&app, "configurable").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reserve_stock_against_every_product_an_order_of_any_type_will_ship__dataset_grouped(
    app: Application,
) -> laravel::Result<()> {
    reserves_stock_for_a_product_of_type(&app, "grouped").await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_reserve_stock_against_every_product_an_order_of_any_type_will_ship__dataset_bundle(
    app: Application,
) -> laravel::Result<()> {
    reserves_stock_for_a_product_of_type(&app, "bundle").await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_reserve_the_ordered_quantity_against_a_configurable_variant_rather_than_its_parent(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_configurable_product(&[100.0, 200.0]).await?;

    let variant = set_product_stock(&product.variants[0], 50).await?;

    shopper.login_as_customer(None).await?;

    let product_id = product.id;

    shopper
        .prepare_cart_for_checkout(product, json!({}), "free_free", None, 3)
        .await?;

    let order = shopper
        .assert_order_placed(
            &shopper
                .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
                .await,
        )
        .await?;

    assert_eq!(
        reserved_quantities_for(&order).await?,
        BTreeMap::from([(variant.sku.clone(), 3)])
    );

    app.assert_database_missing("product_ordered_inventories", json!({ "product_id": product_id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_not_place_a_second_order_from_a_cart_that_has_already_been_ordered(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    shopper.login_as_customer(None).await?;

    let order = shopper
        .assert_order_placed(&shopper.place_order(product.id, json!({})).await?)
        .await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.checkout.cart.index"));

    let cart_id = order
        .cart_id
        .ok_or_else(|| laravel::Error::msg("The order has no cart."))?;

    assert_eq!(Order::query().filter(Order::cart_id.eq(cart_id)).count().await?, 1);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_the_order_when_the_customer_account_is_suspended(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let customer = shopper
        .login_as_customer(Some(create!(Customer::factory() { is_suspended: 1u8 }).await?))
        .await?;

    shopper
        .prepare_cart_for_checkout(product.id, json!({}), "free_free", None, 1)
        .await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
        .await
        .assert_server_error()
        .assert_json_path(
            "message",
            trans("shop::app.checkout.cart.suspended-account-message", &[]),
        );

    app.assert_database_missing("orders", json!({ "customer_email": customer.email }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_the_order_below_the_minimum_order_amount(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    set_config(&[
        ("sales.order_settings.minimum_order.enable", json!("1")),
        ("sales.order_settings.minimum_order.minimum_order_amount", json!("500")),
    ])
    .await?;

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let address = shopper.storefront_address(json!({}));

    shopper
        .place_order(product.id, address.clone())
        .await?
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.checkout.cart.index"));

    app.assert_database_missing("orders", json!({ "customer_email": address["email"] }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_the_order_before_a_payment_method_is_chosen(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = create_simple_product(json!({})).await?;

    let address = shopper.storefront_address(json!({}));

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(address.clone()) }),
        )
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
        .await
        .assert_server_error()
        .assert_json_path("message", trans("shop::app.checkout.cart.specify-payment-method", &[]));

    app.assert_database_missing("orders", json!({ "customer_email": address["email"] }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_the_order_when_the_stock_ran_out_after_the_product_was_added(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    let product = set_product_stock(&create_simple_product(json!({})).await?, 5).await?;

    let address = shopper.storefront_address(json!({}));

    shopper
        .prepare_cart_for_checkout(product.id, address.clone(), "free_free", None, 2)
        .await?;

    set_product_stock(&product, 1).await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.checkout.cart.index"));

    app.assert_database_missing("orders", json!({ "customer_email": address["email"] }))
        .await;
    Ok(())
}

// Guest Checkout

#[laravel::test(app = crate::support::payments::app)]
async fn should_keep_a_guest_on_the_checkout_page_when_guest_checkout_is_allowed(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(true).await?;

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .send(shopper.get(route("shop.checkout.onepage.index")))
        .await
        .assert_ok();
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_guest_to_sign_in_when_guest_checkout_is_off_and_bring_them_back_to_checkout_after_signing_in(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(false).await?;

    let product = create_simple_product(json!({})).await?;

    shopper.add_product_to_cart(product.id, 1, json!({})).await;

    shopper
        .send(shopper.get(route("shop.checkout.onepage.index")))
        .await
        .assert_redirect_to(route("shop.customer.session.index"))
        .assert_session_has("shop.url.intended", route("shop.checkout.onepage.index"));

    let customer = customer_with_password("secret-password").await?;

    let response = sign_in_through_the_form(&shopper, customer.email.as_deref(), "secret-password").await;
    response.assert_redirect_to(route("shop.checkout.onepage.index"));

    assert_customer_authenticated_as(&response, customer.id);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_guest_to_sign_in_from_the_address_step_while_guest_checkout_is_off(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(false).await?;

    let cart_id = id_at(
        &shopper
            .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
            .await,
        "data.id",
    );

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.customer.session.index"));

    app.assert_database_missing(
        "addresses",
        json!({ "cart_id": cart_id, "address_type": CartAddress::ADDRESS_TYPE_BILLING }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_a_guest_to_sign_in_from_the_address_step_when_the_cart_holds_a_downloadable_product(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(true).await?;

    shopper
        .add_downloadable_product_to_cart(&create_downloadable_product(json!({}), &[10.0, 20.0]).await?, 1)
        .await?;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({ "billing": with_shipping(shopper.storefront_address(json!({}))) }),
        )
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.customer.session.index"));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_not_place_a_guest_order_when_guest_checkout_is_turned_off_before_the_order_is_placed(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(true).await?;

    let cart_id = id_at(
        &shopper
            .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
            .await,
        "data.id",
    );

    super::complete_checkout_steps(&shopper, None).await;

    allow_guest_checkout(false).await?;

    shopper
        .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
        .await
        .assert_ok()
        .assert_json_path("data.redirect", true)
        .assert_json_path("data.redirect_url", route("shop.customer.session.index"));

    app.assert_database_missing("orders", json!({ "cart_id": cart_id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_still_place_an_order_for_a_signed_in_customer_while_guest_checkout_is_off(
    app: Application,
) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);

    allow_guest_checkout(false).await?;

    shopper.login_as_customer(None).await?;

    shopper
        .add_product_to_cart(create_simple_product(json!({})).await?.id, 1, json!({}))
        .await;

    shopper
        .post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": with_shipping(shopper.storefront_address(json!({}))),
                "shipping": shopper.storefront_address(json!({})),
            }),
        )
        .await
        .assert_ok()
        .assert_json_path("redirect", false);

    shopper
        .post_json(
            route("shop.checkout.onepage.shipping_methods.store"),
            json!({ "shipping_method": "free_free" }),
        )
        .await
        .assert_ok();

    shopper
        .post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": "cashondelivery" } }),
        )
        .await
        .assert_ok();

    shopper
        .assert_order_placed(
            &shopper
                .post_json(route("shop.checkout.onepage.orders.store"), json!([]))
                .await,
        )
        .await?;
    Ok(())
}
