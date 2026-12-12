//! Port of `packages/Webkul/Admin/tests/Feature/Sales/Orders/CreateOrderTest.php`.

use app::models::checkout::{Cart, CartAddress, CartItem, CartPayment};
use app::models::customer::{Customer, CustomerAddress, Wishlist};
use app::models::product::{Product, ProductDownloadableLink};
use app::models::sales::Order;
use app::product::types::is_stockable;
use app::support::core;
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::sales::{assert_only_json_validation_errors, get_json, params};
use crate::support::order::{OrderItemEntry, create_order};
use crate::support::product::{create_downloadable_product, create_simple_product, create_virtual_product};
use crate::support::{admin_session, assert_price, assert_see_text, fake, login_as_admin, merge, route, route_with};

/// What `createAdminCart()` returns: a customer with a saved address and an empty admin cart for
/// them.
struct AdminCart {
    customer: Customer,
    cart: Cart,
}

/// `createAdminCart()`.
async fn create_admin_cart() -> laravel::Result<AdminCart> {
    let customer = Customer::factory().create().await?;

    create!(CustomerAddress::factory() {
        customer_id: customer.id,
        address_type: CustomerAddress::ADDRESS_TYPE,
    })
    .await?;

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

    Ok(AdminCart { customer, cart })
}

/// `adminCartAddress($customer, $useForShipping)`: the address payload for the given customer,
/// ready to be posted to the admin cart.
async fn admin_cart_address(customer: &Customer, use_for_shipping: bool) -> laravel::Result<Value> {
    let address = create!(CustomerAddress::factory() { customer_id: customer.id }).await?;

    let street = fake(|fake| fake.street_address());

    Ok(merge(
        serde_json::to_value(&address)?,
        json!({
            "address": [street],
            "use_for_shipping": use_for_shipping,
        }),
    ))
}

/// `$product->downloadable_links->pluck('id')->all()`.
async fn downloadable_link_ids(product: &Product) -> laravel::Result<Vec<u32>> {
    let links = ProductDownloadableLink::query()
        .filter(ProductDownloadableLink::product_id.eq(product.id))
        .get()
        .await?;

    Ok(links.iter().map(|link| link.id).collect())
}

/// `CartItem::query()->where('cart_id', $cart->id)->firstOrFail()`.
async fn first_cart_item(cart: &Cart) -> laravel::Result<CartItem> {
    CartItem::query()
        .filter(CartItem::cart_id.eq(cart.id))
        .first_or_fail()
        .await
}

/// `prepareAdminCartForOrder($cart, $customer, $product, $paymentMethod)`: walk an admin cart
/// through items, address, shipping and payment so an order can be placed from it.
async fn prepare_admin_cart_for_order(
    app: &Application,
    session: &Value,
    cart: &Cart,
    customer: &Customer,
    product: &Product,
    payment_method: &str,
) -> laravel::Result<()> {
    get_json(app.post(route_with("admin.sales.cart.items.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({
            "product_id": product.id,
            "quantity": 2,
        }))
        .await
        .assert_ok();

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": admin_cart_address(customer, true).await? }))
        .await
        .assert_ok();

    if is_stockable(&product.r#type) {
        get_json(app.post(route_with(
            "admin.sales.cart.shipping_methods.store",
            vec![cart.id.into()],
        )))
        .with_session(session.clone())
        .json(json!({ "shipping_method": "free_free" }))
        .await
        .assert_ok();
    }

    get_json(app.post(route_with(
        "admin.sales.cart.payment_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "payment": { "method": payment_method } }))
    .await
    .assert_ok();

    Ok(())
}

/// `postJson(route('admin.sales.cart.items.store', $cart->id), $data)`.
async fn add_to_cart(app: &Application, session: &Value, cart: &Cart, data: Value) -> TestResponse {
    get_json(app.post(route_with("admin.sales.cart.items.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(data)
        .await
}

// Customer Search

#[laravel::test(app = crate::support::payments::app)]
async fn should_search_customers_via_email_or_name(app: Application) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with(
        "admin.customers.customers.search",
        params(json!({ "query": customer.first_name })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", customer.id)
    .assert_json_path("data.0.email", &customer.email);
    Ok(())
}

// Cart Creation

#[laravel::test(app = crate::support::payments::app)]
async fn should_create_an_inactive_cart_for_the_customer_to_build_the_order_in(
    app: Application,
) -> laravel::Result<()> {
    let customer = Customer::factory().create().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.post(route("admin.sales.cart.store")))
        .with_session(admin_session(&admin))
        .json(json!({ "customer_id": customer.id }))
        .await;

    response
        .assert_ok()
        .assert_json_path("data.customer_id", customer.id)
        .assert_json_path("data.is_guest", false);

    let cart_id = response.json()["data"]["id"].clone();

    app.assert_database_has(
        "cart",
        json!({
            "id": cart_id,
            "customer_id": customer.id,
            "customer_email": customer.email,
            "is_guest": false,
            "is_active": false,
        }),
    )
    .await;
    Ok(())
}

// Order Create Page

#[laravel::test(app = crate::support::payments::app)]
async fn should_return_the_admin_order_create_page(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let admin = login_as_admin().await?;

    let response = get_json(app.get(route_with("admin.sales.orders.create", vec![cart.id.into()])))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.orders.create.title",
            &[(
                "name",
                format!("{} {}", customer.first_name, customer.last_name).as_str(),
            )],
        ),
    );
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_send_the_admin_to_the_orders_listing_when_the_cart_does_not_exist(
    app: Application,
) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let last: Option<u32> = Cart::query().max(Cart::id).await?;

    get_json(app.get(route_with(
        "admin.sales.orders.create",
        vec![(last.unwrap_or(0) + 1).into()],
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_redirect_to(route("admin.sales.orders.index"));
    Ok(())
}

// Product Search

#[laravel::test(app = crate::support::payments::app)]
async fn should_search_products_for_adding_to_cart(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;

    let name = product.attribute_value("name").await?;

    get_json(app.get(route_with(
        "admin.catalog.products.search",
        params(json!({ "query": name })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", product.id)
    .assert_json_path("data.0.sku", &product.sku);
    Ok(())
}

// Cart Item Management

#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_product_to_the_admin_cart(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 3,
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("data.id", cart.id)
    .assert_json_path("data.items_count", 1)
    .assert_json_path("data.items_qty", 3);

    app.assert_database_has(
        "cart_items",
        json!({
            "cart_id": cart.id,
            "product_id": product.id,
            "quantity": 3,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_update_the_cart_item_quantity(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let cart_item = first_cart_item(&cart).await?;

    get_json(app.put(route_with("admin.sales.cart.items.update", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({
            "qty": { cart_item.id.to_string(): 4 },
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.cart.success-update", &[]),
        )
        .assert_json_path("data.items_qty", 4);

    app.assert_database_has(
        "cart_items",
        json!({
            "id": cart_item.id,
            "quantity": 4,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_remove_an_item_from_the_admin_cart(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let cart_item = first_cart_item(&cart).await?;

    get_json(app.delete(route_with("admin.sales.cart.items.destroy", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "cart_item_id": cart_item.id }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.cart.success-remove", &[]),
        );

    app.assert_database_missing("cart_items", json!({ "id": cart_item.id }))
        .await;
    Ok(())
}

// Addresses

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_a_stockable_cart_is_given_no_shipping_address(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["shipping.first_name"])
        .assert_invalid(&["shipping.address"]);

    app.assert_database_missing("addresses", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_the_billing_address_is_incomplete(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let first_name = fake(|fake| fake.first_name());

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({
            "billing": { "first_name": first_name, "use_for_shipping": true },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["billing.last_name"])
        .assert_invalid(&["billing.email"])
        .assert_invalid(&["billing.address"])
        .assert_invalid(&["billing.country"]);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_billing_address_fields_longer_than_the_address_columns_hold(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let billing = merge(
        admin_cart_address(&customer, true).await?,
        json!({
            "first_name": "a".repeat(256),
            "address": ["b".repeat(200), "c".repeat(60)],
        }),
    );

    let response = get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": billing }))
        .await;

    response.assert_unprocessable();
    assert_only_json_validation_errors(&response, &["billing.first_name", "billing.address"]);

    app.assert_database_missing("addresses", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_copy_the_billing_address_to_the_shipping_address_and_offer_the_shipping_methods(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let address = admin_cart_address(&customer, true).await?;

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": address }))
        .await
        .assert_ok()
        .assert_json_path("redirect", false)
        .assert_json_structure(json!({ "data": ["shippingMethods"] }));

    app.assert_database_has(
        "addresses",
        json!({
            "cart_id": cart.id,
            "address_type": CartAddress::ADDRESS_TYPE_BILLING,
            "first_name": address["first_name"],
        }),
    )
    .await;

    app.assert_database_has(
        "addresses",
        json!({
            "cart_id": cart.id,
            "address_type": CartAddress::ADDRESS_TYPE_SHIPPING,
            "first_name": address["first_name"],
        }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_store_only_a_billing_address_for_a_non_stockable_cart_when_use_for_shipping_is_false(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_virtual_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    let address = admin_cart_address(&customer, false).await?;

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": address }))
        .await
        .assert_ok()
        .assert_json_path("redirect", false)
        .assert_json_structure(json!({ "data": ["payment_methods"] }));

    app.assert_database_has(
        "addresses",
        json!({
            "cart_id": cart.id,
            "address_type": CartAddress::ADDRESS_TYPE_BILLING,
            "first_name": address["first_name"],
        }),
    )
    .await;

    app.assert_database_missing(
        "addresses",
        json!({
            "cart_id": cart.id,
            "address_type": CartAddress::ADDRESS_TYPE_SHIPPING,
        }),
    )
    .await;
    Ok(())
}

// Place Order

#[laravel::test(app = crate::support::payments::app)]
async fn should_place_the_order_from_the_admin_cart_and_remove_the_cart(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({ "price": { "float_value": 100 } })).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    prepare_admin_cart_for_order(&app, &session, &cart, &customer, &product, "cashondelivery").await?;

    let response = get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await;

    response.assert_ok().assert_json_path("data.redirect", true);

    let order = Order::query()
        .filter(Order::cart_id.eq(Some(cart.id as i32)))
        .first_or_fail()
        .await?;

    response.assert_json_path(
        "data.redirect_url",
        route_with("admin.sales.orders.view", vec![order.id.into()]),
    );

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));
    assert_eq!(order.customer_id, Some(customer.id));
    assert_eq!(order.customer_email, customer.email);
    assert_eq!(order.is_guest, Some(false));
    assert_price(
        200.0,
        order
            .grand_total
            .as_ref()
            .map(|total| total.to_string().parse().unwrap_or_default())
            .unwrap_or_default(),
        None,
    );

    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order.id,
            "product_id": product.id,
            "qty_ordered": 2,
        }),
    )
    .await;

    app.assert_database_has(
        "order_payment",
        json!({
            "order_id": order.id,
            "method": "cashondelivery",
        }),
    )
    .await;

    app.assert_database_missing("cart", json!({ "id": cart.id })).await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app_with_online)]
async fn should_refuse_to_place_an_order_paid_through_an_online_payment_method(
    app: Application,
) -> laravel::Result<()> {
    use crate::support::payments::{CASH_ON_DELIVERY, ONLINE};

    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    prepare_admin_cart_for_order(&app, &session, &cart, &customer, &product, CASH_ON_DELIVERY).await?;

    // The order screen offers the methods paid offline, never the online one.
    let offered = get_json(app.post(route_with(
        "admin.sales.cart.shipping_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "shipping_method": "free_free" }))
    .await;
    offered.assert_ok();
    let codes: Vec<String> = offered.json()["payment_methods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|method| method["method"].as_str().map(str::to_owned))
        .collect();
    assert!(codes.contains(&CASH_ON_DELIVERY.to_owned()), "{codes:?}");
    assert!(!codes.contains(&ONLINE.to_owned()), "{codes:?}");

    // Choosing it is refused, and so is an order whose cart was given it some other way.
    get_json(app.post(route_with(
        "admin.sales.cart.payment_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "payment": { "method": ONLINE } }))
    .await
    .assert_forbidden();

    laravel::model::update!(CartPayment::query().filter(CartPayment::cart_id.eq(cart.id)) { method: ONLINE }).await?;

    get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.payment-not-supported", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_an_order_before_a_shipping_address_is_given(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.check-shipping-address", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_an_order_before_a_shipping_method_is_chosen(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": admin_cart_address(&customer, true).await? }))
        .await;

    get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.specify-shipping-method", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_to_place_an_order_before_a_payment_method_is_chosen(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 1,
        }),
    )
    .await;

    get_json(app.post(route_with("admin.sales.cart.addresses.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({ "billing": admin_cart_address(&customer, true).await? }))
        .await;

    get_json(app.post(route_with(
        "admin.sales.cart.shipping_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "shipping_method": "free_free" }))
    .await;

    get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.specify-payment-method", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}

// Wishlist And Recent Orders

#[laravel::test(app = crate::support::payments::app)]
async fn should_list_the_wishlist_items_of_the_customer(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let channel_id = core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .expect("there is a current channel");

    create!(Wishlist {
        customer_id: customer.id,
        channel_id: channel_id,
        product_id: product.id,
    })
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with(
        "admin.customers.customers.wishlist.items",
        vec![customer.id.into()],
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_count_at("data", 1)
    .assert_json_path("data.0.product.id", product.id);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_list_the_recently_ordered_items_of_the_customer(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, .. } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    create_order(
        json!({}),
        vec![OrderItemEntry::of(product.clone())],
        Some(customer.clone()),
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with(
        "admin.customers.customers.orders.recent_items",
        vec![customer.id.into()],
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_count_at("data", 1)
    .assert_json_path("data.0.product.id", product.id);
    Ok(())
}

// Types That Offer No Quantity Box

#[laravel::test(app = crate::support::payments::app)]
async fn should_add_a_downloadable_product_without_being_given_a_quantity(app: Application) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "links": downloadable_link_ids(&product).await?,
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("data.items_count", 1)
    .assert_json_path("data.items_qty", 1);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_hold_a_downloadable_product_at_one_however_many_the_admin_asks_for(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "quantity": 5,
            "links": downloadable_link_ids(&product).await?,
        }),
    )
    .await
    .assert_ok();

    let item = first_cart_item(&cart).await?;

    assert_eq!(item.quantity, 1);
    assert_eq!(item.base_total, item.base_price);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_hold_a_downloadable_product_at_one_when_the_admin_updates_its_quantity(
    app: Application,
) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    add_to_cart(
        &app,
        &session,
        &cart,
        json!({
            "product_id": product.id,
            "links": downloadable_link_ids(&product).await?,
        }),
    )
    .await
    .assert_ok();

    let mut item = first_cart_item(&cart).await?;

    get_json(app.put(route_with("admin.sales.cart.items.update", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({
            "qty": { item.id.to_string(): 5 },
        }))
        .await
        .assert_ok();

    item.refresh().await?;
    assert_eq!(item.quantity, 1);
    Ok(())
}

async fn should_tell_the_admin_which_cart_items_may_have_their_quantity_changed(
    app: Application,
    r#type: &str,
    can_change: bool,
) -> laravel::Result<()> {
    let AdminCart { cart, .. } = create_admin_cart().await?;

    let product = if r#type == "downloadable" {
        create_downloadable_product(json!({}), &[10.0, 20.0]).await?
    } else {
        create_simple_product(json!({})).await?
    };

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    let mut data = json!({ "product_id": product.id });
    if r#type == "downloadable" {
        data["links"] = json!(downloadable_link_ids(&product).await?);
    }

    add_to_cart(&app, &session, &cart, data)
        .await
        .assert_ok()
        .assert_json_path("data.items.0.can_change_qty", can_change);
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_tell_the_admin_which_cart_items_may_have_their_quantity_changed__dataset_downloadable(
    app: Application,
) -> laravel::Result<()> {
    should_tell_the_admin_which_cart_items_may_have_their_quantity_changed(app, "downloadable", false).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_tell_the_admin_which_cart_items_may_have_their_quantity_changed__dataset_simple(
    app: Application,
) -> laravel::Result<()> {
    should_tell_the_admin_which_cart_items_may_have_their_quantity_changed(app, "simple", true).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_tell_the_admin_which_searched_products_may_have_their_quantity_changed(
    app: Application,
) -> laravel::Result<()> {
    let _admin_cart = create_admin_cart().await?;

    let downloadable = create_downloadable_product(json!({}), &[10.0, 20.0]).await?;

    let admin = login_as_admin().await?;

    let name = downloadable.attribute_value("name").await?;

    get_json(app.get(route_with(
        "admin.catalog.products.search",
        params(json!({ "query": name })),
    )))
    .with_session(admin_session(&admin))
    .await
    .assert_ok()
    .assert_json_path("data.0.id", downloadable.id)
    .assert_json_path("data.0.can_change_qty", false);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_place_one_order_when_the_admin_submits_the_cart_twice(app: Application) -> laravel::Result<()> {
    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    prepare_admin_cart_for_order(&app, &session, &cart, &customer, &product, "moneytransfer").await?;

    let submit = || {
        get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
            .with_session(session.clone())
            .json(json!({}))
    };
    let first = submit().await;
    let second = submit().await;

    first.assert_ok();
    second.assert_ok();

    let orders = Order::query()
        .filter(Order::cart_id.eq(Some(cart.id as i32)))
        .get()
        .await?;
    assert_eq!(orders.len(), 1, "one order for the cart");
    let view = route_with("admin.sales.orders.view", vec![orders[0].id.into()]);
    first.assert_json_path("data.redirect_url", &view);
    second.assert_json_path("data.redirect_url", &view);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_neither_offer_nor_accept_a_manual_method_switched_off(app: Application) -> laravel::Result<()> {
    use crate::support::payments::{CASH_ON_DELIVERY, MONEY_TRANSFER};

    let AdminCart { customer, cart } = create_admin_cart().await?;

    let product = create_simple_product(json!({})).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    prepare_admin_cart_for_order(&app, &session, &cart, &customer, &product, MONEY_TRANSFER).await?;

    crate::support::set_config(&[("sales.payment_methods.moneytransfer.active", json!("0"))]).await?;

    let offered = get_json(app.post(route_with(
        "admin.sales.cart.shipping_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "shipping_method": "free_free" }))
    .await;
    offered.assert_ok();
    let codes: Vec<String> = offered.json()["payment_methods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|method| method["method"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(codes, [CASH_ON_DELIVERY]);

    get_json(app.post(route_with(
        "admin.sales.cart.payment_methods.store",
        vec![cart.id.into()],
    )))
    .with_session(session.clone())
    .json(json!({ "payment": { "method": MONEY_TRANSFER } }))
    .await
    .assert_forbidden();

    // The cart chose it before it was switched off: the order is refused all the same.
    get_json(app.post(route_with("admin.sales.orders.store", vec![cart.id.into()])))
        .with_session(session.clone())
        .json(json!({}))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.orders.create.payment-not-supported", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;
    Ok(())
}
