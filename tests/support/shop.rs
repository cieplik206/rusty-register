//! Port of `packages/Webkul/Shop/tests/Concerns/ShopTestBench.php` and the helpers it brings in
//! (`AssertionHelpers`, `AuthHelpers`, `CartHelpers`, `CheckoutHelpers`, `PricingHelpers`).
//!
//! The bench's requests share a shopper's session, as Laravel's test client does between the
//! requests of one test: a [`Shopper`] carries the session cookie, the signed-in customer and the
//! host from one request to the next. `ProductTestBench` and `OrderTestBench`, which the PHP bench
//! also uses, are [`super::product`] and [`super::order`].

use std::sync::{Mutex, MutexGuard, PoisonError};

use app::checkout;
use app::checkout::cart::{Cart as CartFacade, CartSession};
use app::events::{CatalogRuleUpdated, ProductUpdated};
use app::http::auth;
use app::models::cart_rule::{CartRule, CartRuleCoupon};
use app::models::catalog_rule::CatalogRule;
use app::models::core::Channel;
use app::models::customer::Customer;
use app::models::product::{
    Product, ProductAttributeValue, ProductBundleOption, ProductBundleOptionProduct, ProductCustomerGroupPrice,
    ProductDownloadableLink, ProductGroupedProduct,
};
use app::models::sales::Order;
use app::product::types;
use app::support::faker::{numerify, safe_email};
use app::support::{core, php};
use laravel::db::{self, values};
use laravel::http::Method;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use laravel::time::{Dates, ToSpan, civil};
use serde_json::{Value, json};

use super::product::{decimal, fresh, get_attribute_map};
use super::{assert_price, customer_session, fake, is_empty, json_values, merge, route};

/// A shopper browsing the storefront: the test case the PHP bench's methods run on.
pub struct Shopper {
    app: Application,
    state: Mutex<ShopperState>,
}

#[derive(Default)]
struct ShopperState {
    session: Option<String>,
    customer_id: Option<u32>,
    logged_out: bool,
    host: Option<String>,
    cart_id: Option<u32>,
    review: Value,
}

/// A product as `prepareCartForCheckout` takes it: its id, or the product itself (`int|Product`).
pub enum ProductOrId {
    Id(u32),
    Product(Box<Product>),
}

impl From<u32> for ProductOrId {
    fn from(id: u32) -> Self {
        Self::Id(id)
    }
}

impl From<Product> for ProductOrId {
    fn from(product: Product) -> Self {
        Self::Product(Box::new(product))
    }
}

impl MakesHttpRequests for Shopper {
    /// A request in the shopper's session, as the shopper's customer and on the shopper's host.
    /// Send it with [`Shopper::send`] so the next request carries on the session.
    fn request(&self, method: Method, uri: impl AsRef<str>) -> TestRequest {
        let state = self.state();
        let mut request = self.app.request(method, uri);

        if let Some(session) = &state.session {
            request = request.cookie(&self.app.config().session.cookie, session);
        }
        if let Some(customer_id) = state.customer_id {
            request = request.with_session(customer_session(customer_id));
        } else if state.logged_out {
            request = request.with_session(json!({ auth::customer::SESSION_KEY: null }));
        }
        if let Some(host) = &state.host {
            request = request.header("host", host);
        }

        request
    }
}

impl Shopper {
    /// A guest with a fresh session.
    pub fn new(app: &Application) -> Self {
        Self {
            app: app.clone(),
            state: Mutex::new(ShopperState::default()),
        }
    }

    /// Sends a request, keeping the session it leaves for the shopper's next request.
    pub async fn send(&self, request: TestRequest) -> TestResponse {
        let response = request.await;

        if let Some(session) = response.cookie(&self.app.config().session.cookie) {
            self.state().session = Some(session);
        }
        if let Some(cart_id) = response
            .session("cart")
            .and_then(|cart| cart.as_u64().or_else(|| cart["id"].as_u64()))
        {
            self.state().cart_id = Some(cart_id as u32);
        }

        response
    }

    /// The `Cart` facade a direct call in the test works on: the shopper's customer, else the
    /// guest cart their session keeps.
    pub async fn cart_facade(&self) -> laravel::Result<CartFacade> {
        let (customer_id, cart_id) = {
            let state = self.state();
            (state.customer_id, state.cart_id)
        };

        let session = CartSession::default();
        if let Some(cart_id) = cart_id {
            session.put("cart", json!({ "id": cart_id }));
        }

        let customer = match customer_id {
            Some(id) => Some(Customer::find_or_fail(id).await?),
            None => None,
        };

        Ok(CartFacade::new(session, customer))
    }

    /// `getJson($uri)`.
    pub async fn get_json(&self, uri: impl AsRef<str>) -> TestResponse {
        self.send(
            self.get(uri)
                .header("content-type", "application/json")
                .header("accept", "application/json"),
        )
        .await
    }

    /// `postJson($uri, $data)`.
    pub async fn post_json(&self, uri: impl AsRef<str>, data: Value) -> TestResponse {
        let payment = uri.as_ref() == route("shop.checkout.onepage.payment_methods.store");
        let response = self.send(self.post(uri).json(data)).await;
        if payment && response.status() == 200 {
            self.state().review = response.json()["cart"]["quote_version"].clone();
        }
        response
    }

    pub async fn confirm(&self, mut body: Value) -> TestResponse {
        body["quote_version"] = self.state().review.clone();
        self.post_json(route("shop.checkout.onepage.orders.store"), body).await
    }

    /// `putJson($uri, $data)`.
    pub async fn put_json(&self, uri: impl AsRef<str>, data: Value) -> TestResponse {
        self.send(self.put(uri).json(data)).await
    }

    /// `deleteJson($uri, $data)`.
    pub async fn delete_json(&self, uri: impl AsRef<str>, data: Value) -> TestResponse {
        self.send(self.delete(uri).json(data)).await
    }

    fn state(&self) -> MutexGuard<'_, ShopperState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // Assertion Helpers

    /// `assertCartHasProduct($productId, $expectedQty)`: the shopper's cart holds the product in the
    /// quantity. PHP defaults the quantity to 1.
    pub async fn assert_cart_has_product(&self, product_id: u32, expected_qty: i32) -> &Self {
        let response = self.get_json(route("shop.api.checkout.cart.index")).await;
        let cart_id = data_get(&response.json(), "data.id");

        assert!(
            !cart_id.is_null(),
            "Product {product_id} should be in the cart, but there is no cart."
        );

        self.app
            .assert_database_has(
                "cart_items",
                json!({ "cart_id": cart_id, "product_id": product_id, "quantity": expected_qty }),
            )
            .await;

        self
    }

    /// `assertCartIsEmpty()`: the shopper's cart has no items.
    pub async fn assert_cart_is_empty(&self) -> &Self {
        let response = self.get_json(route("shop.api.checkout.cart.index")).await;
        let items_count = data_get(&response.json(), "data.items_count");

        assert!(
            items_count.is_null() || items_count.as_i64() == Some(0),
            "Cart should be empty."
        );

        self
    }

    /// `assertCartItemPrice($response, $expectedPrice, $itemIndex)`: the price of the cart item at
    /// the position, counting the items in the order they were added. PHP defaults the index to 0.
    pub fn assert_cart_item_price(&self, response: &TestResponse, expected_price: f64, item_index: usize) -> &Self {
        let mut items = match data_get(&response.json(), "data.items") {
            Value::Array(items) => items,
            _ => Vec::new(),
        };
        items.sort_by_key(|item| item["id"].as_u64());

        let price = items
            .get(item_index)
            .map(|item| number(&item["price"]))
            .unwrap_or_default();
        assert_price(expected_price, price, None);

        self
    }

    /// `assertCartDiscount($response, $expectedDiscount)`.
    pub fn assert_cart_discount(&self, response: &TestResponse, expected_discount: f64) -> &Self {
        assert_price(
            expected_discount,
            number(&data_get(&response.json(), "data.discount_amount")),
            None,
        );

        self
    }

    /// `assertCartGrandTotal($expectedTotal)`.
    pub async fn assert_cart_grand_total(&self, expected_total: f64) -> &Self {
        let response = self.get_json(route("shop.api.checkout.cart.index")).await;

        assert_price(
            expected_total,
            number(&data_get(&response.json(), "data.grand_total")),
            None,
        );

        self
    }

    /// `assertOrderPlaced($response)`: the response sends the customer to the success page, the
    /// order exists with its payment and items, and the cart it came from is no longer active.
    pub async fn assert_order_placed(&self, response: &TestResponse) -> laravel::Result<Order> {
        response
            .assert_ok()
            .assert_json_path("data.redirect", true)
            .assert_json_path("data.redirect_url", route("shop.checkout.onepage.success"))
            .assert_session_present("order_id");

        let order_id = response
            .session("order_id")
            .and_then(Value::as_u64)
            .ok_or_else(|| laravel::Error::msg("The session holds no order id."))?;
        let order = Order::query().find_or_fail(order_id as u32).await?;

        assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));

        self.app
            .assert_database_has("order_payment", json!({ "order_id": order.id }))
            .await;
        self.app
            .assert_database_has("order_items", json!({ "order_id": order.id }))
            .await;
        self.app
            .assert_database_has("cart", json!({ "id": order.cart_id, "is_active": false }))
            .await;

        Ok(order)
    }

    // Auth Helpers

    /// `loginAsCustomer($customer)`: the shopper signs in as the customer, a new one when `None`.
    pub async fn login_as_customer(&self, customer: Option<Customer>) -> laravel::Result<Customer> {
        let customer = match customer {
            Some(customer) => customer,
            None => Customer::factory().create().await?,
        };

        let mut state = self.state();
        state.customer_id = Some(customer.id);
        state.logged_out = false;

        Ok(customer)
    }

    /// `actAsCustomerGroup($customerGroupId)`: the shopper signs in as a new customer of the group,
    /// or keeps browsing as a guest when no group is given.
    pub async fn act_as_customer_group(&self, customer_group_id: Option<u32>) -> laravel::Result<Option<Customer>> {
        let Some(customer_group_id) = customer_group_id else {
            return Ok(None);
        };

        let customer = create!(Customer::factory() { customer_group_id: customer_group_id }).await?;

        self.login_as_customer(Some(customer)).await.map(Some)
    }

    /// `asGuest()`: the shopper signs out of the customer guard.
    pub fn as_guest(&self) -> &Self {
        let mut state = self.state();
        state.customer_id = None;
        state.logged_out = true;
        drop(state);

        self
    }

    /// `forChannel($channel)`: the shopper's requests go to the channel's hostname.
    pub fn for_channel(&self, channel: &Channel) -> &Self {
        let host = match channel.hostname.as_deref() {
            Some(hostname) if !hostname.is_empty() => url_host(hostname).unwrap_or(hostname).to_owned(),
            _ => "localhost".to_owned(),
        };

        self.state().host = Some(host);

        self
    }

    // Cart Helpers

    /// `forgetResolvedCart()`. PHP forgets the cart facade's instance, which the shared test
    /// container keeps between requests; each request here resolves its cart afresh, so there is
    /// nothing to forget.
    pub fn forget_resolved_cart(&self) {}

    /// `buyNowToken($cartId)`: the opaque buy now token the storefront puts in a URL for the cart.
    pub fn buy_now_token(&self, cart_id: u32) -> laravel::Result<String> {
        checkout::cart::buy_now_token(cart_id)
    }

    /// `parseBuyNowToken($token)`: the cart id a buy now token resolves back to.
    pub fn parse_buy_now_token(&self, token: Option<&str>) -> Option<u32> {
        checkout::cart::parse_buy_now_token(token)
    }

    /// `addProductToCart($productId, $quantity, $extra)`: the product added through the cart API.
    /// PHP defaults the quantity to 1 and the extra fields to `[]`.
    pub async fn add_product_to_cart(&self, product_id: u32, quantity: i32, extra: Value) -> TestResponse {
        self.post_json(
            route("shop.api.checkout.cart.store"),
            merge(
                json!({ "product_id": product_id, "quantity": quantity, "is_buy_now": 0 }),
                extra,
            ),
        )
        .await
    }

    /// `addConfigurableProductToCart($product, $qty)`: the product's first variant added.
    pub async fn add_configurable_product_to_cart(&self, product: &Product, qty: i32) -> laravel::Result<TestResponse> {
        let variant = Product::query()
            .filter(Product::parent_id.eq(product.id))
            .order_by(Product::id)
            .first_or_fail()
            .await?;

        Ok(self
            .add_product_to_cart(product.id, qty, json!({ "selected_configurable_option": variant.id }))
            .await)
    }

    /// `addGroupedProductToCart($product, $qty)`: every associated product of the grouped product
    /// added in the quantity.
    pub async fn add_grouped_product_to_cart(&self, product: &Product, qty: i32) -> laravel::Result<TestResponse> {
        let associated: Vec<u32> = ProductGroupedProduct::query()
            .filter(ProductGroupedProduct::product_id.eq(product.id))
            .order_by(ProductGroupedProduct::id)
            .pluck(ProductGroupedProduct::associated_product_id)
            .await?;

        let qtys: serde_json::Map<String, Value> =
            associated.into_iter().map(|id| (id.to_string(), json!(qty))).collect();

        Ok(self.add_product_to_cart(product.id, 1, json!({ "qty": qtys })).await)
    }

    /// `addBundleProductToCart($product, $qty)`: the bundle with the first product of its first
    /// option added.
    pub async fn add_bundle_product_to_cart(&self, product: &Product, qty: i32) -> laravel::Result<TestResponse> {
        let option = ProductBundleOption::query()
            .filter(ProductBundleOption::product_id.eq(product.id))
            .order_by(ProductBundleOption::id)
            .first_or_fail()
            .await?;
        let option_product = ProductBundleOptionProduct::query()
            .filter(ProductBundleOptionProduct::product_bundle_option_id.eq(option.id))
            .order_by(ProductBundleOptionProduct::id)
            .first_or_fail()
            .await?;

        let option_id = option.id.to_string();

        Ok(self
            .add_product_to_cart(
                product.id,
                qty,
                json!({
                    "bundle_options": { option_id.clone(): [option_product.id] },
                    "bundle_option_qty": { option_id: qty },
                }),
            )
            .await)
    }

    /// `addDownloadableProductToCart($product, $qty)`: the product added with all its links.
    pub async fn add_downloadable_product_to_cart(&self, product: &Product, qty: i32) -> laravel::Result<TestResponse> {
        let links: Vec<u32> = ProductDownloadableLink::query()
            .filter(ProductDownloadableLink::product_id.eq(product.id))
            .order_by(ProductDownloadableLink::id)
            .pluck(ProductDownloadableLink::id)
            .await?;

        Ok(self
            .add_product_to_cart(product.id, qty, json!({ "links": links }))
            .await)
    }

    /// `addProductByType($product, $qty)`: the product added with the payload its type needs.
    pub async fn add_product_by_type(&self, product: &Product, qty: i32) -> laravel::Result<TestResponse> {
        match product.r#type.as_str() {
            "simple" | "virtual" => Ok(self.add_product_to_cart(product.id, qty, json!({})).await),
            "configurable" => self.add_configurable_product_to_cart(product, qty).await,
            "grouped" => self.add_grouped_product_to_cart(product, qty).await,
            "bundle" => self.add_bundle_product_to_cart(product, qty).await,
            "downloadable" => self.add_downloadable_product_to_cart(product, qty).await,
            other => Err(laravel::Error::msg(format!("Unsupported product type: {other}"))),
        }
    }

    /// `updateCartItem($cartItemId, $quantity)`.
    pub async fn update_cart_item(&self, cart_item_id: u32, quantity: i32) -> TestResponse {
        self.put_json(
            route("shop.api.checkout.cart.update"),
            json!({ "qty": { cart_item_id.to_string(): quantity } }),
        )
        .await
    }

    /// `removeCartItem($cartItemId)`.
    pub async fn remove_cart_item(&self, cart_item_id: u32) -> TestResponse {
        self.delete_json(
            route("shop.api.checkout.cart.destroy"),
            json!({ "cart_item_id": cart_item_id }),
        )
        .await
    }

    /// `applyCoupon($code)`.
    pub async fn apply_coupon(&self, code: &str) -> TestResponse {
        self.post_json(route("shop.api.checkout.cart.coupon.apply"), json!({ "code": code }))
            .await
    }

    // Checkout Helpers

    /// `storefrontAddress($overrides)`: a complete storefront address payload, with a state that
    /// belongs to its country.
    pub fn storefront_address(&self, overrides: Value) -> Value {
        let (first_name, last_name, email, street, city, postcode, phone) = fake(|fake| {
            (
                fake.first_name(),
                fake.last_name(),
                safe_email(fake),
                fake.street_address(),
                fake.city(),
                numerify(fake, "#####"),
                numerify(fake, "##########"),
            )
        });

        merge(
            json!({
                "first_name": first_name,
                "last_name": last_name,
                "email": email,
                "address": [street],
                "city": city,
                "postcode": postcode,
                "phone": phone,
                "country": "US",
                "state": "CA",
            }),
            overrides,
        )
    }

    /// `prepareCartForCheckout($product, $addressOverrides, $shippingMethod, $paymentMethod, $quantity)`:
    /// a cart ready for order placement, its id returned. Cash on delivery is chosen for a cart
    /// that ships, money transfer otherwise, unless a payment method is given. PHP defaults the
    /// shipping method to `free_free` and the quantity to 1.
    pub async fn prepare_cart_for_checkout(
        &self,
        product: impl Into<ProductOrId>,
        address_overrides: Value,
        shipping_method: &str,
        payment_method: Option<&str>,
        quantity: i32,
    ) -> laravel::Result<u32> {
        let cart_response = match product.into() {
            ProductOrId::Product(product) => self.add_product_by_type(&product, quantity).await?,
            ProductOrId::Id(id) => self.add_product_to_cart(id, quantity, json!({})).await,
        };

        cart_response.assert_ok();

        let cart = cart_response.json();
        let cart_id = data_get(&cart, "data.id")
            .as_u64()
            .ok_or_else(|| laravel::Error::msg("The cart response holds no cart id."))? as u32;
        let stockable = truthy(&data_get(&cart, "data.have_stockable_items"));

        let address = self.storefront_address(address_overrides);

        self.post_json(
            route("shop.checkout.onepage.addresses.store"),
            json!({
                "billing": merge(address.clone(), json!({ "use_for_shipping": true })),
                "shipping": address,
            }),
        )
        .await;

        if stockable {
            self.post_json(
                route("shop.checkout.onepage.shipping_methods.store"),
                json!({ "shipping_method": shipping_method }),
            )
            .await;
        }

        let payment_method = payment_method.unwrap_or(if stockable { "cashondelivery" } else { "moneytransfer" });

        self.post_json(
            route("shop.checkout.onepage.payment_methods.store"),
            json!({ "payment": { "method": payment_method } }),
        )
        .await;

        Ok(cart_id)
    }

    /// `placeOrder($product, $addressOverrides)`: an order placed for the product, and the order
    /// placement response.
    pub async fn place_order(
        &self,
        product: impl Into<ProductOrId>,
        address_overrides: Value,
    ) -> laravel::Result<TestResponse> {
        self.prepare_cart_for_checkout(product, address_overrides, "free_free", None, 1)
            .await?;

        Ok(self.confirm(json!({})).await)
    }
}

// Pricing Helpers

/// `setSpecialPriceOnProduct($product, $price, $from, $to)`: a special price on the product,
/// bounded by the `Y-m-d` dates given, and the product reindexed.
pub async fn set_special_price_on_product(
    product: &Product,
    price: f64,
    from: Option<&str>,
    to: Option<&str>,
) -> laravel::Result<()> {
    let attributes = get_attribute_map().await?;
    let value_of = |code: &str| {
        let attribute_id = attributes[code].id;
        ProductAttributeValue::query()
            .filter(ProductAttributeValue::product_id.eq(product.id))
            .filter(ProductAttributeValue::attribute_id.eq(attribute_id))
    };

    update!(value_of("special_price") { float_value: Some(decimal(price)) }).await?;

    if let Some(from) = from {
        update!(value_of("special_price_from") { date_value: Some(date(from)?) }).await?;
    }

    if let Some(to) = to {
        update!(value_of("special_price_to") { date_value: Some(date(to)?) }).await?;
    }

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// `setSpecialPriceInForce($product, $price, $fromInDays, $toInDays)`: a special price in force
/// between the offsets in days from today.
pub async fn set_special_price_in_force(
    product: &Product,
    price: f64,
    from_in_days: Option<i64>,
    to_in_days: Option<i64>,
) -> laravel::Result<()> {
    let in_days = |days: i64| php::now().plus(days.days()).format("%Y-%m-%d").to_string();

    set_special_price_on_product(
        product,
        price,
        from_in_days.map(in_days).as_deref(),
        to_in_days.map(in_days).as_deref(),
    )
    .await
}

/// `setCustomerGroupPrice($product, $customerGroupIds, $valueType, $value, $qty)`: a customer group
/// price on the product for each group, and the product reindexed. PHP defaults the quantity to 1.
pub async fn set_customer_group_price(
    product: &Product,
    customer_group_ids: &[u32],
    value_type: &str,
    value: f64,
    qty: i32,
) -> laravel::Result<()> {
    for customer_group_id in customer_group_ids {
        create!(ProductCustomerGroupPrice::factory() {
            qty: qty,
            value_type: value_type,
            value: decimal(value),
            product_id: product.id,
            customer_group_id: *customer_group_id,
        })
        .await?;
    }

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    Ok(())
}

/// `listedPrice($product)`: the price the product is listed at for the current shopper's customer
/// group.
pub async fn listed_price(product: &Product) -> laravel::Result<f64> {
    types::minimal_price(&fresh(product).await?).await
}

/// `createCatalogRuleForPricing($overrides, $customerGroups)`: an indexed catalog rule with no date
/// bounds, so it is priced for yesterday, today and tomorrow. PHP defaults the groups to
/// `[1, 2, 3]`.
///
/// Mirrors `CatalogRule::factory()->withIndex([$channelId], $customerGroups)->create(...)`.
pub async fn create_catalog_rule_for_pricing(
    overrides: Value,
    customer_groups: &[u32],
) -> laravel::Result<CatalogRule> {
    let channel_id = current_channel_id().await?;
    let (uuid, description) = fake(|fake| (fake.uuid().to_string(), fake.sentence()));

    let mut rule = create!(CatalogRule {
        name: format!("test-catalog-rule-{uuid}"),
        description: description,
        starts_from: None::<civil::Date>,
        ends_till: None::<civil::Date>,
        status: true,
        action_type: "by_percent",
        discount_amount: Decimal::from(20),
    })
    .await?;

    if !is_empty(&overrides) {
        rule.update_values(json_values(&overrides)).await?;
    }

    db::table("catalog_rule_channels")
        .insert(values! { catalog_rule_id: rule.id, channel_id: channel_id })
        .await?;
    for customer_group_id in customer_groups {
        db::table("catalog_rule_customer_groups")
            .insert(values! { catalog_rule_id: rule.id, customer_group_id: *customer_group_id })
            .await?;
    }

    CatalogRuleUpdated {
        catalog_rule: rule.clone(),
    }
    .dispatch()
    .await?;

    Ok(rule)
}

/// `createCartRuleForPricing($overrides, $customerGroups)`: a cart rule for the current channel and
/// the customer groups. PHP defaults the groups to `[1, 2, 3]`.
///
/// Mirrors `CartRule::factory()->afterCreating(...)->create(...)`.
pub async fn create_cart_rule_for_pricing(overrides: Value, customer_groups: &[u32]) -> laravel::Result<CartRule> {
    let channel_id = current_channel_id().await?;
    let (uuid, description) = fake(|fake| (fake.uuid().to_string(), fake.sentence()));

    let mut rule = create!(CartRule {
        name: format!("test-rule-{uuid}"),
        description: description,
        coupon_type: 0,
        use_auto_generation: false,
        usage_per_customer: 100,
        uses_per_coupon: 100,
        times_used: 0u32,
        condition_type: 2i8,
        action_type: "by_fixed",
        discount_amount: Decimal::from(50),
        end_other_rules: false,
        uses_attribute_conditions: false,
        discount_quantity: 0,
        discount_step: "0",
        apply_to_shipping: false,
        free_shipping: false,
        sort_order: 0u32,
        status: true,
    })
    .await?;

    if !is_empty(&overrides) {
        rule.update_values(json_values(&overrides)).await?;
    }

    for customer_group_id in customer_groups {
        db::table("cart_rule_customer_groups")
            .insert(values! { cart_rule_id: rule.id, customer_group_id: *customer_group_id })
            .await?;
    }
    db::table("cart_rule_channels")
        .insert(values! { cart_rule_id: rule.id, channel_id: channel_id })
        .await?;

    Ok(rule)
}

/// `createCouponCartRule($code, $overrides, $customerGroups)`: a cart rule with a specific coupon
/// code.
pub async fn create_coupon_cart_rule(
    code: &str,
    overrides: Value,
    customer_groups: &[u32],
) -> laravel::Result<CartRule> {
    let cart_rule = create_cart_rule_for_pricing(
        merge(json!({ "coupon_type": 1, "use_auto_generation": 0 }), overrides),
        customer_groups,
    )
    .await?;

    create!(CartRuleCoupon {
        cart_rule_id: cart_rule.id,
        code: code,
        usage_limit: 100u32,
        usage_per_customer: 100u32,
        r#type: 0u32,
        is_primary: true,
    })
    .await?;

    Ok(cart_rule)
}

/// `core()->getCurrentChannel()->id`.
async fn current_channel_id() -> laravel::Result<u32> {
    core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `data_get($json, $path)` with a dot-notation path.
pub fn data_get(json: &Value, path: &str) -> Value {
    path.split('.')
        .try_fold(json, |value, key| match value {
            Value::Array(items) => key.parse::<usize>().ok().and_then(|index| items.get(index)),
            value => value.get(key),
        })
        .cloned()
        .unwrap_or(Value::Null)
}

/// `(float) $value` for a JSON price, which the API may give as a number or a formatted string.
fn number(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or_default(),
        Value::String(text) => text.parse().unwrap_or_default(),
        _ => 0.0,
    }
}

/// `(bool) $value`.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty() && text != "0",
        _ => true,
    }
}

/// `parse_url($url, PHP_URL_HOST)`: the host of an absolute URL, without its port.
fn url_host(url: &str) -> Option<&str> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, host)| host);
    let host = host.split(':').next()?;

    (!host.is_empty()).then_some(host)
}

fn date(text: &str) -> laravel::Result<civil::Date> {
    text.parse()
        .map_err(|error| laravel::Error::msg(format!("[{text}] is not a Y-m-d date: {error}")))
}
