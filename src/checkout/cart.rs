//! Port of `packages/Webkul/Checkout/src/Cart.php`, the `Cart` facade.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::db::{self, Values, col};
use laravel::model::{Created, create, update};
use serde_json::{Map, Value, json};

use super::events::{
    CartDestroyed, CartDestroying, CartItemAdded, CartItemAdding, CartItemDeleted, CartItemDeleting, CartItemUpdated,
    CartItemUpdating, CartItemsTaxCalculated, CartItemsTaxCalculating, CartItemsValidated, CartItemsValidating,
    CartShippingTaxCalculated, CartShippingTaxCalculating, CartTotalsCollected, CartTotalsCollecting,
};
use super::{cart_address, cart_tax, decimal, float, float_or_zero};
use crate::customer::events::{WishlistItemCreated, WishlistItemCreating, WishlistItemUpdated, WishlistItemUpdating};
use crate::models::checkout::{Cart as CartModel, CartAddress, CartItem};
use crate::models::customer::{Customer, Wishlist};
use crate::models::product::Product;
use crate::product::data::{is_empty, sql_value, to_number};
use crate::product::type_instance::{CartRequestRefused, type_instance};
use crate::product::types;
use crate::shipping;
use crate::support::core::{self, config::is_truthy};
use crate::support::php;
use crate::support::translator::trans;
use crate::tax;

/// `Cart::BUY_NOW_CARTS_KEY`: the session key remembering the buy now carts the visitor made.
pub const BUY_NOW_CARTS_KEY: &str = "buy_now_cart_ids";

/// The columns of `cart_items` a cart line fills (`CartItem::$guarded` leaves all but the id and
/// timestamps fillable).
const CART_ITEM_COLUMNS: [&str; 30] = [
    "quantity",
    "sku",
    "type",
    "name",
    "coupon_code",
    "weight",
    "total_weight",
    "base_total_weight",
    "price",
    "base_price",
    "custom_price",
    "total",
    "base_total",
    "tax_percent",
    "tax_amount",
    "base_tax_amount",
    "discount_percent",
    "discount_amount",
    "base_discount_amount",
    "price_incl_tax",
    "base_price_incl_tax",
    "total_incl_tax",
    "base_total_incl_tax",
    "applied_tax_rate",
    "parent_id",
    "product_id",
    "cart_id",
    "tax_category_id",
    "applied_cart_rule_ids",
    "additional",
];

/// Port of `Webkul\Checkout\Cart::buyNowToken`: the opaque token the storefront puts in a URL
/// for a buy now cart, the cart id encrypted.
pub fn buy_now_token(cart_id: u32) -> laravel::Result<String> {
    laravel::crypt::encrypt_string(&cart_id.to_string())
}

/// Port of `Webkul\Checkout\Cart::parseBuyNowToken`: the cart id a token stands for, or `None`
/// when it is absent or was tampered with.
pub fn parse_buy_now_token(token: Option<&str>) -> Option<u32> {
    let token = token.filter(|token| !token.is_empty())?;

    let cart_id = laravel::crypt::decrypt_string(token).ok()?;

    Some(php_int(&Value::String(cart_id)))
}

/// Port of `Webkul\Checkout\Exceptions\BillingAddressNotFoundException`: a shipping address was
/// written before the cart had a billing address.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct BillingAddressNotFound(pub String);

/// The session the cart keeps its `cart` key in (`session('cart')`): the visitor's session in a
/// request. Clones share the same values.
#[derive(Clone, Debug, Default)]
pub struct CartSession(Arc<Mutex<Map<String, Value>>>);

impl CartSession {
    /// `session()->has($key)`.
    pub fn has(&self, key: &str) -> bool {
        self.values().get(key).is_some_and(|value| !value.is_null())
    }

    /// `session()->get($key)`.
    pub fn get(&self, key: &str) -> Option<Value> {
        self.values().get(key).cloned()
    }

    /// `session()->put($key, $value)`.
    pub fn put(&self, key: &str, value: Value) {
        self.values().insert(key.to_owned(), value);
    }

    /// `session()->forget($key)`.
    pub fn forget(&self, key: &str) {
        self.values().remove(key);
    }

    fn values(&self) -> std::sync::MutexGuard<'_, Map<String, Value>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the facade holds: whether `initCart` ran yet, the cart (`$this->cart`) and the unsaved
/// address set as both its billing and shipping address relations, if any.
#[derive(Default)]
struct Held {
    initialized: bool,
    cart: Option<CartModel>,
    unsaved_address: Option<UnsavedCartAddress>,
}

/// `(new CartAddress)->fill(['country' => .., 'state' => .., 'postcode' => .., 'cart_id' => ..])`:
/// the destination a shipping estimate quotes for, never saved.
#[derive(Clone, Debug)]
pub struct UnsavedCartAddress {
    pub cart_id: u32,
    pub country: Option<String>,
    pub state: Option<String>,
    pub postcode: Option<String>,
}

impl UnsavedCartAddress {
    /// The address as tax rates read it.
    pub fn tax_address(&self) -> tax::TaxAddress {
        tax::TaxAddress {
            country: self.country.clone(),
            state: self.state.clone(),
            postcode: self.postcode.clone(),
        }
    }
}

/// Port of `Webkul\Checkout\Cart`: the visitor's cart, held for the session it was built with
/// and the customer signed in, if any.
pub struct Cart {
    session: CartSession,
    customer: Option<Customer>,
    held: Mutex<Held>,
}

impl Cart {
    /// `app(Cart::class)`: the cart of the session for the signed-in customer, if any. The held
    /// cart is read (`initCart`) on first use.
    pub fn new(session: CartSession, customer: Option<Customer>) -> Self {
        Self {
            session,
            customer,
            held: Mutex::new(Held::default()),
        }
    }

    /// The session the cart keeps its `cart` key in.
    pub fn session(&self) -> &CartSession {
        &self.session
    }

    /// Port of `Webkul\Checkout\Cart::initCart`: hold the cart of the customer, or the guest cart
    /// the session points at.
    pub async fn init_cart(&self, customer: Option<&Customer>) -> laravel::Result<()> {
        let customer = customer.or(self.customer.as_ref());

        let cart = match customer {
            Some(customer) => active_cart_of(customer.id).await?,
            None => self.session_cart().await?,
        };

        self.hold(cart);

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::refreshCart`: reload the held cart from its row.
    pub async fn refresh_cart(&self) -> laravel::Result<()> {
        let Some(cart) = self.current().await? else {
            return Ok(());
        };

        match CartModel::find(cart.id).await? {
            Some(cart) => self.hold(Some(cart)),
            None => self.forget_cart(),
        }

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::setCart`: hold the cart, and point the session at it when it
    /// is a guest basket.
    pub async fn set_cart(&self, cart: CartModel) -> laravel::Result<()> {
        let id = cart.id;
        let owned = match cart.customer_id {
            Some(customer_id) => Customer::find(customer_id).await?.is_some(),
            None => false,
        };
        let is_buy_now = cart.is_buy_now.unwrap_or_default();

        self.hold(Some(cart));

        if owned || is_buy_now {
            return Ok(());
        }

        self.session.put("cart", json!({ "id": id }));

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::getCart`: the cart held, if any.
    pub async fn get_cart(&self) -> laravel::Result<Option<CartModel>> {
        self.current().await
    }

    /// Port of `Webkul\Checkout\Cart::removeCart`: delete the cart, announcing it
    /// (`checkout.cart.destroy.*`), and stop holding it.
    pub async fn remove_cart(&self, cart: &CartModel) -> laravel::Result<()> {
        let held_id = self.current().await?.map(|held| held.id);

        CartDestroying { cart_id: cart.id }.dispatch().await?;

        CartModel::query().filter(CartModel::id.eq(cart.id)).delete().await?;

        if held_id == Some(cart.id) {
            self.hold(None);
        }

        if self.session_cart_id() == Some(cart.id) {
            self.session.forget("cart");
        }

        CartDestroyed { cart_id: cart.id }.dispatch().await?;

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::activateCart`: hold the cart of the id again, active.
    pub async fn activate_cart(&self, cart_id: u32) -> laravel::Result<()> {
        self.current().await?;

        let Some(mut cart) = CartModel::find(cart_id).await? else {
            return Ok(());
        };

        update!(cart { is_active: true }).await?;

        self.set_cart(cart).await
    }

    /// Port of `Webkul\Checkout\Cart::deActivateCart`: deactivate the cart held and go back to
    /// the basket the session points at.
    pub async fn deactivate_cart(&self) -> laravel::Result<()> {
        let Some(cart) = self.current().await? else {
            return Ok(());
        };

        update!(CartModel::query().filter(CartModel::id.eq(cart.id)) { is_active: false }).await?;

        self.hold(None);

        if self.session_cart_id() == Some(cart.id) {
            self.session.forget("cart");
        }

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::createBuyNowCart`: an inactive cart of its own holding the
    /// product, which is mirrored into the basket.
    pub async fn create_buy_now_cart(&self, product: &Product, data: Value) -> laravel::Result<CartModel> {
        let basket = self.current().await?;

        let buy_now_cart = self.prepare_cart(true, true, None).await?;

        self.hold(Some(buy_now_cart.clone()));

        if let Err(error) = Box::pin(self.add_product(product, data.clone())).await {
            if let Some(cart) = self.held() {
                self.remove_cart(&cart).await?;
            }

            self.hold(basket);

            return Err(error);
        }

        self.hold(basket.clone());

        if let Err(error) = Box::pin(self.add_product(product, data)).await {
            self.remove_cart(&buy_now_cart).await?;

            self.hold(basket);

            return Err(error);
        }

        self.remember_buy_now_cart(buy_now_cart.id);

        CartModel::query().find_or_fail(buy_now_cart.id).await
    }

    /// Port of `Webkul\Checkout\Cart::useBuyNowCart`: hold the buy now cart of the id when the
    /// visitor owns it.
    pub async fn use_buy_now_cart(&self, cart_id: u32) -> laravel::Result<bool> {
        self.current().await?;

        let cart = CartModel::find(cart_id).await?;

        let Some(cart) = cart.filter(|cart| self.owns_buy_now_cart(cart)) else {
            return Ok(false);
        };

        self.hold(Some(cart));

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::removeBuyNowItemsFromBasket`: take the quantities the buy now
    /// cart mirrored into the basket back out of it.
    pub async fn remove_buy_now_items_from_basket(&self, cart_id: u32) -> laravel::Result<()> {
        let current = self.current().await?;

        let Some(buy_now_cart) = CartModel::find(cart_id).await? else {
            return Ok(());
        };

        if !buy_now_cart.is_buy_now.unwrap_or_default() {
            return Ok(());
        }

        let Some(basket) = self.buy_now_basket(&buy_now_cart).await? else {
            return Ok(());
        };

        self.set_cart(basket.clone()).await?;

        let basket_items = basket.items().order_by(CartItem::id).get().await?;

        for buy_now_item in buy_now_cart.items().order_by(CartItem::id).get().await? {
            let buy_now_additional = buy_now_item.additional.clone().unwrap_or(Value::Null);

            let mut basket_item = None;

            for item in &basket_items {
                if let Some(product) = Product::find(item.product_id).await?
                    && type_instance(&product)
                        .compare_cart_options(item.additional.as_ref().unwrap_or(&Value::Null), &buy_now_additional)
                        .await?
                {
                    basket_item = Some(item);

                    break;
                }
            }

            let Some(basket_item) = basket_item else {
                continue;
            };

            let remaining = i64::from(basket_item.quantity) - i64::from(buy_now_item.quantity);

            if remaining > 0 {
                self.update_items(json!({ "qty": { basket_item.id.to_string(): remaining } }))
                    .await?;
            } else {
                self.remove_item(basket_item.id).await?;
            }
        }

        self.collect_totals().await?;

        self.hold(current);

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::mergeCart`: fold the guest cart the session points at into
    /// the customer's cart, or adopt it when the customer has none.
    pub async fn merge_cart(&self, customer: &Customer) -> laravel::Result<()> {
        self.current().await?;

        self.adopt_buy_now_carts(customer).await?;

        let Some(guest_cart) = self.session_cart().await? else {
            return Ok(());
        };

        let Some(cart) = active_cart_of(customer.id).await? else {
            return self.adopt_guest_cart(customer, guest_cart).await;
        };

        self.set_cart(cart).await?;

        self.merge_guest_cart_items(guest_cart).await
    }

    /// Port of `Webkul\Checkout\Cart::addProduct`: put the product into the cart, creating the
    /// cart when there is none (`checkout.cart.add.*`).
    pub async fn add_product(&self, product: &Product, data: Value) -> laravel::Result<CartModel> {
        let channel_id = self.current().await?.map(|cart| cart.channel_id);

        if !product.is_available_in_channel(channel_id).await? {
            return Err(laravel::Error::msg(trans("shop::app.checkout.cart.inactive-add", &[])));
        }

        CartItemAdding { product_id: product.id }.dispatch().await?;

        let cart = match self.held() {
            Some(cart) => cart,
            None => self.create_cart().await?,
        };

        let mut request = match data.clone() {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        request.insert("cart_id".into(), cart.id.into());

        let cart_products = match Box::pin(type_instance(product).prepare_for_cart(&cart, Value::Object(request))).await
        {
            Ok(cart_products) => cart_products,
            Err(error) if error.downcast_ref::<CartRequestRefused>().is_some() => {
                let count = cart.all_items().count().await?;

                if count == 0 {
                    self.remove_cart(&cart).await?;
                } else {
                    self.collect_totals().await?;
                }

                return Err(error);
            }
            Err(error) => return Err(error),
        };

        self.persist_cart_products(&cart, cart_products, &data).await?;

        shipping::remove_all_shipping_rates(self).await?;

        self.collect_totals().await?;

        let Some(cart) = self.held() else {
            return Err(laravel::Error::msg(trans(
                "shop::app.checkout.cart.index.empty-product",
                &[],
            )));
        };

        CartItemAdded { cart: cart.clone() }.dispatch().await?;

        Ok(cart)
    }

    /// Port of `Webkul\Checkout\Cart::removeItem`: remove the item from the cart
    /// (`checkout.cart.delete.*`); false when it is not there.
    pub async fn remove_item(&self, item_id: u32) -> laravel::Result<bool> {
        let Some(cart) = self.current().await? else {
            return Ok(false);
        };

        if cart.items().filter(CartItem::id.eq(item_id)).first().await?.is_none() {
            return Ok(false);
        }

        CartItemDeleting { item_id }.dispatch().await?;

        shipping::remove_all_shipping_rates(self).await?;

        if CartItem::destroy([item_id]).await? == 0 {
            return Ok(false);
        }

        CartItemDeleted { item_id }.dispatch().await?;

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::updateItems`: give the items their posted quantities
    /// (`$data['qty'][$itemId]`), announcing each (`checkout.cart.update.*`).
    pub async fn update_items(&self, data: Value) -> laravel::Result<bool> {
        if self.current().await?.is_none() {
            return Err(laravel::Error::msg(trans(
                "shop::app.checkout.cart.index.empty-product",
                &[],
            )));
        }

        let quantities = data.get("qty").and_then(Value::as_object).cloned().unwrap_or_default();

        for (item_id, quantity) in quantities {
            let item_id = php_int(&Value::String(item_id));

            let Some(item) = self.updatable_cart_item(item_id).await? else {
                continue;
            };

            let mut quantity = to_number(&quantity).unwrap_or(0.0);

            if quantity <= 0.0 {
                self.remove_item(item_id).await?;

                return Err(laravel::Error::msg(trans("shop::app.checkout.cart.illegal", &[])));
            }

            let product = Product::query().find_or_fail(item.product_id).await?;

            if !types::show_quantity_box(&product.r#type) {
                quantity = 1.0;
            }

            let quantity = quantity as u32;

            let mut updating = item.clone();
            updating.quantity = quantity;

            if !is_item_have_quantity(&updating).await? {
                return Err(laravel::Error::msg(trans(
                    "shop::app.checkout.cart.inventory-warning",
                    &[],
                )));
            }

            CartItemUpdating { item: updating.clone() }.dispatch().await?;

            let item = cart_item_quantity_update(item, quantity).await?;

            CartItemUpdated { item }.dispatch().await?;
        }

        shipping::remove_all_shipping_rates(self).await?;

        self.collect_totals().await?;

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::getItemByProduct`: the cart item already holding the product
    /// with the same options.
    pub async fn get_item_by_product(
        &self,
        data: Value,
        parent_data: Option<Value>,
    ) -> laravel::Result<Option<CartItem>> {
        let Some(cart) = self.current().await? else {
            return Ok(None);
        };

        let additional = data.get("additional").cloned().unwrap_or(Value::Null);

        for item in cart.all_items().order_by(CartItem::id).get().await? {
            let Some(product) = Product::find(item.product_id).await? else {
                continue;
            };

            if !type_instance(&product)
                .compare_cart_options(item.additional.as_ref().unwrap_or(&Value::Null), &additional)
                .await?
            {
                continue;
            }

            if additional.get("parent_id").is_none_or(Value::is_null) && item.parent_id.is_none() {
                return Ok(Some(item));
            }

            let Some(parent_id) = item.parent_id else {
                continue;
            };

            let Some(parent) = CartItem::find(parent_id).await? else {
                continue;
            };

            let Some(parent_product) = Product::find(parent.product_id).await? else {
                continue;
            };

            let parent_data = match parent_data.as_ref().filter(|data| !is_empty(data)) {
                Some(parent_data) => parent_data.clone(),
                None => Value::Object(core::load().await?.request().input.clone()),
            };

            if type_instance(&parent_product)
                .compare_cart_options(parent.additional.as_ref().unwrap_or(&Value::Null), &parent_data)
                .await?
            {
                return Ok(Some(item));
            }
        }

        Ok(None)
    }

    /// Port of `Webkul\Checkout\Cart::customerAddressId`: the id of the customer's saved address
    /// a posted cart address was taken from.
    pub async fn customer_address_id(&self, params: Value) -> laravel::Result<Option<u32>> {
        let Some(cart) = self.current().await? else {
            return Ok(None);
        };

        cart_address::customer_address_id(&cart, &params).await
    }

    /// Port of `Webkul\Checkout\Cart::saveAddresses`: write the posted billing and shipping
    /// addresses and the customer details taken from them.
    pub async fn save_addresses(&self, params: Value) -> laravel::Result<()> {
        let Some(cart) = self.current().await? else {
            return Ok(());
        };

        cart_address::save(&cart, &params).await?;

        self.set_customer_personnel_details().await?;

        self.reset_shipping_method().await?;

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::updateOrCreateBillingAddress`.
    pub async fn update_or_create_billing_address(&self, params: Value) -> laravel::Result<CartAddress> {
        let Some(cart) = self.current().await? else {
            return Err(laravel::Error::msg(trans(
                "shop::app.checkout.cart.index.empty-product",
                &[],
            )));
        };

        cart_address::update_or_create_billing(&cart, &params).await
    }

    /// Port of `Webkul\Checkout\Cart::updateOrCreateShippingAddress`: fails with
    /// [`BillingAddressNotFound`] before the cart has a billing address.
    pub async fn update_or_create_shipping_address(&self, params: Value) -> laravel::Result<Option<CartAddress>> {
        let Some(cart) = self.current().await? else {
            return Err(laravel::Error::msg(trans(
                "shop::app.checkout.cart.index.empty-product",
                &[],
            )));
        };

        cart_address::update_or_create_shipping(&cart, &params).await
    }

    /// Port of `Webkul\Checkout\Cart::setCustomerPersonnelDetails`: copy the signed-in customer's
    /// details onto the cart.
    pub async fn set_customer_personnel_details(&self) -> laravel::Result<()> {
        let Some(mut cart) = self.current().await? else {
            return Ok(());
        };

        let customer = match cart.customer_id {
            Some(customer_id) => Customer::find(customer_id).await?,
            None => None,
        };
        let billing_address = cart.billing_address().first().await?;

        let billing = || {
            billing_address
                .as_ref()
                .ok_or_else(|| laravel::Error::msg("Attempt to read property on null: the cart has no billing address"))
        };

        let email = match customer.as_ref().and_then(|customer| customer.email.clone()) {
            Some(email) => Some(email),
            None => billing()?.email.clone(),
        };
        let first_name = match &customer {
            Some(customer) => customer.first_name.clone(),
            None => billing()?.first_name.clone(),
        };
        let last_name = match &customer {
            Some(customer) => customer.last_name.clone(),
            None => billing()?.last_name.clone(),
        };

        update!(cart {
            customer_email: email,
            customer_first_name: first_name,
            customer_last_name: last_name,
        })
        .await?;

        self.hold(Some(cart));

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::resetShippingMethod`: drop the collected rates and the chosen
    /// shipping method.
    pub async fn reset_shipping_method(&self) -> laravel::Result<bool> {
        if self.current().await?.is_none() {
            return Ok(false);
        }

        shipping::remove_all_shipping_rates(self).await?;

        let Some(mut cart) = self.held() else {
            return Ok(false);
        };

        update!(cart {
            shipping_method: None::<String>
        })
        .await?;

        self.hold(Some(cart));

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::setCouponCode`.
    pub async fn set_coupon_code(&self, code: Option<&str>) -> laravel::Result<&Self> {
        let Some(mut cart) = self.current().await? else {
            return Ok(self);
        };

        update!(cart {
            coupon_code: code.map(str::to_owned)
        })
        .await?;

        self.hold(Some(cart));

        Ok(self)
    }

    /// Port of `Webkul\Checkout\Cart::removeCouponCode`.
    pub async fn remove_coupon_code(&self) -> laravel::Result<&Self> {
        self.set_coupon_code(None).await
    }

    /// Port of `Webkul\Checkout\Cart::moveToWishlist`: move the cart item to the signed-in
    /// customer's wishlist (`customer.wishlist.*`, `checkout.cart.delete.*`).
    pub async fn move_to_wishlist(&self, item_id: u32, quantity: u32) -> laravel::Result<bool> {
        let Some(cart) = self.current().await? else {
            return Ok(false);
        };

        let Some(cart_item) = cart.items().filter(CartItem::id.eq(item_id)).first().await? else {
            return Ok(false);
        };

        let existing = matching_wishlist_item(&cart, &cart_item).await?;

        if existing.is_some() {
            WishlistItemUpdating {
                product_id: cart_item.product_id,
            }
            .dispatch()
            .await?;
        } else {
            WishlistItemCreating {
                product_id: cart_item.product_id,
            }
            .dispatch()
            .await?;
        }

        shipping::remove_all_shipping_rates(self).await?;

        CartItemDeleting { item_id: cart_item.id }.dispatch().await?;

        let moved =
            db::transaction(async |_| move_item_to_wishlist(&cart, &cart_item, existing.clone(), quantity).await)
                .await?;

        CartItemDeleted { item_id: cart_item.id }.dispatch().await?;

        if existing.is_some() {
            WishlistItemUpdated { item: moved }.dispatch().await?;
        } else {
            WishlistItemCreated { item: moved }.dispatch().await?;
        }

        self.refresh_cart().await?;

        self.collect_totals().await?;

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::getErrors`: what keeps the cart from checking out, keyed as
    /// the storefront reads it (`error_code`, `message`, and `amount` below the minimum).
    pub async fn get_errors(&self) -> laravel::Result<Map<String, Value>> {
        if self.current().await?.is_none() {
            return Ok(error(
                "CART_NOT_FOUND",
                trans("shop::app.checkout.cart.index.empty-product", &[]),
            ));
        }

        if !self.is_items_have_sufficient_quantity().await? {
            return Ok(error(
                "INSUFFICIENT_QUANTITY",
                trans("shop::app.checkout.cart.inventory-warning", &[]),
            ));
        }

        if !self.have_minimum_order_amount().await? {
            return self.minimum_order_amount_error().await;
        }

        Ok(Map::new())
    }

    /// Port of `Webkul\Checkout\Cart::getOrderAmount`: the amount the minimum order is measured
    /// against.
    pub async fn get_order_amount(&self) -> laravel::Result<f64> {
        let Some(cart) = self.current().await? else {
            return Ok(0.0);
        };

        let core = core::load().await?;

        let mut minimum_order_amount = float_or_zero(cart.sub_total.as_ref());

        if core.config_flag("sales.order_settings.minimum_order.include_discount_amount") {
            return Ok(minimum_order_amount - float_or_zero(cart.discount_amount.as_ref()));
        }

        if core.config_flag("sales.order_settings.minimum_order.include_tax_to_amount") {
            minimum_order_amount += float_or_zero(cart.tax_total.as_ref());
        }

        Ok(minimum_order_amount)
    }

    /// Port of `Webkul\Checkout\Cart::haveMinimumOrderAmount`.
    pub async fn have_minimum_order_amount(&self) -> laravel::Result<bool> {
        let core = core::load().await?;

        if !core.config_flag("sales.order_settings.minimum_order.enable") {
            return Ok(true);
        }

        let minimum = php_int(&core.config_data("sales.order_settings.minimum_order.minimum_order_amount"));

        Ok(self.get_order_amount().await? >= f64::from(minimum))
    }

    /// Port of `Webkul\Checkout\Cart::collectTotals`: total the cart again
    /// (`checkout.cart.collect.totals.*`).
    pub async fn collect_totals(&self) -> laravel::Result<&Self> {
        if !self.validate_items().await? {
            self.refresh_cart().await?;
        }

        let Some(cart) = self.held() else {
            return Ok(self);
        };

        CartTotalsCollecting { cart }.dispatch().await?;

        self.calculate_items_tax().await?;

        self.calculate_shipping_tax().await?;

        self.refresh_cart().await?;

        let Some(mut cart) = self.held() else {
            return Ok(self);
        };

        let totals = Totals::of(&cart).await?;
        let cart_currency_code = core::load().await?.current_currency_code();

        update!(cart {
            sub_total: decimal(totals.sub_total),
            base_sub_total: decimal(totals.base_sub_total),
            sub_total_incl_tax: decimal(totals.sub_total_incl_tax),
            base_sub_total_incl_tax: decimal(totals.base_sub_total_incl_tax),
            grand_total: decimal(totals.grand_total),
            base_grand_total: decimal(totals.base_grand_total),
            tax_total: decimal(totals.tax_total),
            base_tax_total: decimal(totals.base_tax_total),
            discount_amount: decimal(totals.discount_amount),
            base_discount_amount: decimal(totals.base_discount_amount),
            shipping_amount: decimal(totals.shipping_amount),
            base_shipping_amount: decimal(totals.base_shipping_amount),
            shipping_amount_incl_tax: decimal(totals.shipping_amount_incl_tax),
            base_shipping_amount_incl_tax: decimal(totals.base_shipping_amount_incl_tax),
            items_qty: decimal(totals.items_qty),
            items_count: totals.items_count,
            cart_currency_code: cart_currency_code,
        })
        .await?;

        self.hold(Some(cart.clone()));

        CartTotalsCollected { cart }.dispatch().await?;

        Ok(self)
    }

    /// Port of `Webkul\Checkout\Cart::validateItems`: drop the items that can no longer be bought
    /// (`checkout.cart.validate.items.*`), removing an emptied cart.
    pub async fn validate_items(&self) -> laravel::Result<bool> {
        let Some(cart) = self.current().await? else {
            return Ok(false);
        };

        CartItemsValidating { cart: cart.clone() }.dispatch().await?;

        let items = cart.items().order_by(CartItem::id).get().await?;

        if items.is_empty() {
            self.remove_cart(&cart).await?;

            return Ok(false);
        }

        let mut is_invalid = false;

        for item in items {
            let validation = match Product::find(item.product_id).await? {
                Some(product) => Some(type_instance(&product).validate_cart_item(&item).await?),
                None => None,
            };

            let item_inactive = validation
                .as_ref()
                .is_none_or(|validation| validation.is_item_inactive());

            if item_inactive {
                self.remove_item(item.id).await?;

                is_invalid = true;
            } else if let Some(item) = CartItem::find(item.id).await? {
                let item_base_price = if tax::is_inclusive_tax_product_prices().await? {
                    float(&item.base_price_incl_tax)
                } else {
                    float(&item.base_price)
                };

                let base_price = item.custom_price.as_ref().map_or(item_base_price, float);

                let price = core::load().await?.convert_price(base_price, None).await?;

                if price != float(&item.price) {
                    refresh_item_price(item, base_price, price).await?;
                }
            }

            is_invalid = is_invalid || validation.is_some_and(|validation| validation.is_cart_invalid());
        }

        CartItemsValidated { cart }.dispatch().await?;

        Ok(!is_invalid)
    }

    /// Port of `Webkul\Checkout\Cart::calculateItemsTax` (`checkout.cart.calculate.items.tax.*`).
    pub async fn calculate_items_tax(&self) -> laravel::Result<()> {
        let Some(cart) = self.current().await? else {
            return Ok(());
        };

        CartItemsTaxCalculating { cart: cart.clone() }.dispatch().await?;

        cart_tax::calculate_items_tax(&cart, self.unsaved_address().as_ref()).await?;

        CartItemsTaxCalculated { cart }.dispatch().await?;

        Ok(())
    }

    /// Port of `Webkul\Checkout\Cart::calculateShippingTax`
    /// (`checkout.cart.calculate.shipping.tax.*`).
    pub async fn calculate_shipping_tax(&self) -> laravel::Result<()> {
        let Some(cart) = self.current().await? else {
            return Ok(());
        };

        CartShippingTaxCalculating { cart: cart.clone() }.dispatch().await?;

        cart_tax::calculate_shipping_tax(&cart, self.unsaved_address().as_ref()).await?;

        CartShippingTaxCalculated { cart }.dispatch().await?;

        Ok(())
    }

    /// The cart held, reading it (`initCart`) on first use.
    async fn current(&self) -> laravel::Result<Option<CartModel>> {
        if !self.lock().initialized {
            self.init_cart(None).await?;
        }

        Ok(self.held())
    }

    /// `$this->cart`.
    fn held(&self) -> Option<CartModel> {
        self.lock().cart.clone()
    }

    /// Holds the cart again after a write elsewhere in the facade saved the held model itself, so
    /// the relations set on it stay.
    pub(super) fn replace_held(&self, cart: CartModel) {
        let mut held = self.lock();

        held.initialized = true;
        held.cart = Some(cart);
    }

    /// `$this->cart = $cart`: a model read afresh, without the relations set on the last one.
    fn hold(&self, cart: Option<CartModel>) {
        let mut held = self.lock();

        held.initialized = true;
        held.cart = cart;
        held.unsaved_address = None;
    }

    /// `$cart->setRelation('billing_address', $address)` and
    /// `$cart->setRelation('shipping_address', $address)` on the held cart: the unsaved address
    /// stands for both until the cart is read again.
    pub fn set_unsaved_address(&self, address: UnsavedCartAddress) {
        self.lock().unsaved_address = Some(address);
    }

    /// The unsaved address set on the held cart, if any.
    pub fn unsaved_address(&self) -> Option<UnsavedCartAddress> {
        self.lock().unsaved_address.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Port of `Cart::createCart`: a new basket for the visitor, held.
    async fn create_cart(&self) -> laravel::Result<CartModel> {
        let cart = self.prepare_cart(false, true, None).await?;

        self.set_cart(cart.clone()).await?;

        Ok(cart)
    }

    /// Port of `Cart::createCart(['customer' => $customer, 'is_active' => false])` for the facade's
    /// customer: an inactive cart, in the channel given or the current one, which the facade then
    /// holds.
    pub async fn create_inactive_cart(&self, channel_id: Option<u32>) -> laravel::Result<CartModel> {
        let cart = self.prepare_cart(false, false, channel_id).await?;

        self.set_cart(cart.clone()).await?;

        Ok(cart)
    }

    /// Port of `Cart::prepareCartData` with the cart written: in the channel given (the current one
    /// by default) and the current currencies, for the signed-in customer if any.
    async fn prepare_cart(
        &self,
        is_buy_now: bool,
        is_active: bool,
        channel_id: Option<u32>,
    ) -> laravel::Result<CartModel> {
        let core = core::load().await?;

        let channel_id = match channel_id {
            Some(channel_id) => channel_id,
            None => core
                .current_channel()
                .map(|channel| channel.id)
                .ok_or_else(|| laravel::Error::msg("core() has no current channel"))?,
        };
        let base_currency_code = core.base_currency_code();

        let mut create = CartModel::create()
            .is_guest(true)
            .channel_id(channel_id)
            .global_currency_code(base_currency_code.clone())
            .base_currency_code(base_currency_code)
            .channel_currency_code(
                core.channel_base_currency_of_current()
                    .map(|currency| currency.code.clone()),
            )
            .cart_currency_code(core.current_currency_code());

        create = if is_buy_now {
            create.is_active(false).is_buy_now(true)
        } else {
            create.is_active(is_active)
        };

        if let Some(customer) = &self.customer {
            create = create
                .is_guest(false)
                .customer_id(customer.id)
                .customer_first_name(customer.first_name.clone())
                .customer_last_name(customer.last_name.clone())
                .customer_email(customer.email.clone());
        }

        create.await
    }

    /// Port of `Cart::forgetCart`.
    fn forget_cart(&self) {
        self.hold(None);

        if self.session.has("cart") {
            self.session.forget("cart");
        }
    }

    /// Port of `Cart::sessionCartId`: the id `session('cart')` points at, when it is the shape the
    /// cart writes.
    fn session_cart_id(&self) -> Option<u32> {
        let cart = self.session.get("cart")?;

        let id = cart.as_object()?.get("id").filter(|id| !id.is_null())?;

        Some(php_int(id))
    }

    /// Port of `Cart::sessionCart`: the active guest cart the session points at; the key is
    /// forgotten otherwise.
    async fn session_cart(&self) -> laravel::Result<Option<CartModel>> {
        if let Some(cart_id) = self.session_cart_id().filter(|id| *id != 0)
            && let Some(cart) = CartModel::find(cart_id).await?
            && cart.is_active.unwrap_or_default()
            && cart.customer_id.is_none()
        {
            return Ok(Some(cart));
        }

        self.session.forget("cart");

        Ok(None)
    }

    /// Port of `Cart::buyNowBasket`: the basket a buy now cart mirrored its product into.
    async fn buy_now_basket(&self, buy_now_cart: &CartModel) -> laravel::Result<Option<CartModel>> {
        match buy_now_cart.customer_id {
            Some(customer_id) => active_cart_of(customer_id).await,
            None => self.session_cart().await,
        }
    }

    /// Port of `Cart::ownsBuyNowCart`.
    fn owns_buy_now_cart(&self, cart: &CartModel) -> bool {
        if !cart.is_buy_now.unwrap_or_default() {
            return false;
        }

        if self.remembered_buy_now_cart_ids().contains(&cart.id) {
            return true;
        }

        self.customer
            .as_ref()
            .is_some_and(|customer| cart.customer_id.unwrap_or_default() == customer.id)
    }

    /// Port of `Cart::rememberBuyNowCart`.
    fn remember_buy_now_cart(&self, cart_id: u32) {
        let mut ids = self.remembered_buy_now_cart_ids();

        if !ids.contains(&cart_id) {
            ids.push(cart_id);
        }

        self.session.put(BUY_NOW_CARTS_KEY, json!(ids));
    }

    /// Port of `Cart::rememberedBuyNowCartIds`.
    fn remembered_buy_now_cart_ids(&self) -> Vec<u32> {
        match self.session.get(BUY_NOW_CARTS_KEY) {
            Some(Value::Array(ids)) => ids.iter().map(php_int).collect(),
            _ => Vec::new(),
        }
    }

    /// Port of `Cart::adoptBuyNowCarts`: hand the buy now carts the guest made to the customer.
    async fn adopt_buy_now_carts(&self, customer: &Customer) -> laravel::Result<()> {
        for cart_id in self.remembered_buy_now_cart_ids() {
            if let Some(mut cart) = CartModel::find(cart_id).await?
                && cart.is_buy_now.unwrap_or_default()
                && cart.customer_id.is_none()
            {
                update!(cart {
                    customer_id: customer.id,
                    is_guest: false,
                })
                .await?;
            }
        }

        Ok(())
    }

    /// Port of `Cart::adoptGuestCart`: the guest cart becomes the customer's.
    async fn adopt_guest_cart(&self, customer: &Customer, mut guest_cart: CartModel) -> laravel::Result<()> {
        update!(guest_cart {
            customer_id: customer.id,
            is_guest: false,
            customer_first_name: customer.first_name.clone(),
            customer_last_name: customer.last_name.clone(),
            customer_email: customer.email.clone(),
        })
        .await?;

        self.session.forget("cart");

        self.set_cart(guest_cart).await
    }

    /// Port of `Cart::mergeGuestCartItems`: add the guest cart's products to the cart held, then
    /// remove the guest cart.
    async fn merge_guest_cart_items(&self, guest_cart: CartModel) -> laravel::Result<()> {
        for guest_cart_item in guest_cart.items().order_by(CartItem::id).get().await? {
            let Some(product) = Product::find(guest_cart_item.product_id).await? else {
                continue;
            };

            let additional = guest_cart_item.additional.clone().unwrap_or(Value::Null);

            let _ = Box::pin(self.add_product(&product, additional)).await;
        }

        self.collect_totals().await?;

        self.remove_cart(&guest_cart).await
    }

    /// Port of `Cart::isItemsHaveSufficientQuantity`.
    async fn is_items_have_sufficient_quantity(&self) -> laravel::Result<bool> {
        let Some(cart) = self.current().await? else {
            return Ok(false);
        };

        for item in cart.items().order_by(CartItem::id).get().await? {
            if !is_item_have_quantity(&item).await? {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Port of `Cart::minimumOrderAmountError`.
    async fn minimum_order_amount_error(&self) -> laravel::Result<Map<String, Value>> {
        let core = core::load().await?;

        let description = core.config_str("sales.order_settings.minimum_order.description");
        let configured_minimum = php_int(&core.config_data("sales.order_settings.minimum_order.minimum_order_amount"));

        let message = if description.is_empty() {
            trans("shop::app.checkout.cart.minimum-order-message", &[])
        } else {
            description
        };

        let amount = if configured_minimum != 0 {
            f64::from(configured_minimum)
        } else {
            self.get_order_amount().await?
        };

        let mut error = error("MINIMUM_ORDER_AMOUNT", message);
        error.insert("amount".into(), core.format_price(Some(amount), None).into());

        Ok(error)
    }

    /// Port of `Cart::updatableCartItem`: the item of the cart held, failing on a disabled product.
    async fn updatable_cart_item(&self, item_id: u32) -> laravel::Result<Option<CartItem>> {
        let cart_id = self.held().map(|cart| cart.id);

        let Some(item) = CartItem::find(item_id).await? else {
            return Ok(None);
        };

        if Some(item.cart_id) != cart_id {
            return Ok(None);
        }

        let product = Product::query().find_or_fail(item.product_id).await?;

        if !is_truthy(&product.attribute_value("status").await?) {
            return Err(laravel::Error::msg(trans("shop::app.checkout.cart.inactive", &[])));
        }

        Ok(Some(item))
    }

    /// Port of `Cart::persistCartProducts`: write the cart lines the product type prepared, adding
    /// to the lines already holding the same product and options.
    async fn persist_cart_products(
        &self,
        cart: &CartModel,
        cart_products: Vec<Value>,
        data: &Value,
    ) -> laravel::Result<()> {
        db::transaction(async |_| {
            let mut parent_cart_item: Option<CartItem> = None;

            for mut cart_product in cart_products {
                let cart_item = self
                    .get_item_by_product(cart_product.clone(), Some(data.clone()))
                    .await?;

                let has_parent = cart_product
                    .get("parent_id")
                    .is_some_and(|parent_id| !parent_id.is_null());

                if has_parent {
                    cart_product["parent_id"] = parent_cart_item.as_ref().map(|parent| parent.id).into();
                }

                let cart_item = match cart_item {
                    None => create_cart_item(&cart_product, cart.id).await?,
                    Some(cart_item)
                        if has_parent && cart_item.parent_id != parent_cart_item.as_ref().map(|parent| parent.id) =>
                    {
                        let _ = cart_item;

                        create_cart_item(&cart_product, cart.id).await?
                    }
                    Some(cart_item) => update_cart_item(cart_item, &cart_product).await?,
                };

                if parent_cart_item.is_none() {
                    parent_cart_item = Some(cart_item);
                }
            }

            Ok(())
        })
        .await
    }
}

/// `$this->cartRepository->findOneWhere(['customer_id' => $id, 'is_active' => 1])`.
async fn active_cart_of(customer_id: u32) -> laravel::Result<Option<CartModel>> {
    CartModel::query()
        .filter(CartModel::customer_id.eq(customer_id))
        .filter(CartModel::is_active.eq(true))
        .first()
        .await
}

/// Port of `AbstractType::isItemHaveQuantity` (and `Configurable::isItemHaveQuantity`, which asks
/// the chosen variant, and `Booking::isItemHaveQuantity`, which asks the booking's type helper).
async fn is_item_have_quantity(item: &CartItem) -> laravel::Result<bool> {
    let Some(product) = Product::find(item.product_id).await? else {
        return Ok(false);
    };

    if product.r#type == "booking" {
        return crate::booking_product::cart::is_item_have_quantity(item).await;
    }

    let product = if product.r#type == "configurable" {
        let child = CartItem::query()
            .filter(CartItem::parent_id.eq(item.id))
            .first()
            .await?;

        match child {
            Some(child) => Product::query().find_or_fail(child.product_id).await?,
            None => return Ok(false),
        }
    } else {
        product
    };

    type_instance(&product)
        .have_sufficient_quantity(i32::try_from(item.quantity).unwrap_or(i32::MAX))
        .await
}

/// Port of `Cart::matchingWishlistItem`: the customer's wishlist row for the item's product with
/// the same options.
async fn matching_wishlist_item(cart: &CartModel, cart_item: &CartItem) -> laravel::Result<Option<Wishlist>> {
    let Some(customer_id) = cart.customer_id else {
        return Ok(None);
    };

    let candidates = Wishlist::query()
        .filter(Wishlist::customer_id.eq(customer_id))
        .filter(Wishlist::product_id.eq(cart_item.product_id))
        .order_by(Wishlist::id)
        .get()
        .await?;

    let product = Product::query().find_or_fail(cart_item.product_id).await?;
    let additional = cart_item.additional.clone().unwrap_or(Value::Null);

    for candidate in candidates {
        let options = match &candidate.additional {
            Some(Value::Object(options)) if !options.is_empty() => Value::Object(options.clone()),
            _ => json!({ "product_id": candidate.product_id }),
        };

        if type_instance(&product)
            .compare_cart_options(&additional, &options)
            .await?
        {
            return Ok(Some(candidate));
        }
    }

    Ok(None)
}

/// Port of `Cart::moveItemToWishlist`: add the quantity to the matching wishlist row, or create
/// one, and delete the cart item.
async fn move_item_to_wishlist(
    cart: &CartModel,
    cart_item: &CartItem,
    existing: Option<Wishlist>,
    quantity: u32,
) -> laravel::Result<Wishlist> {
    let wishlist_item = match existing {
        Some(existing) => {
            let mut additional = match &existing.additional {
                Some(Value::Object(additional)) => additional.clone(),
                _ => Map::new(),
            };
            let current = additional.get("quantity").and_then(to_number).unwrap_or(1.0);
            additional.insert("quantity".into(), json!(current as i64 + i64::from(quantity)));

            let mut updated = existing.clone();
            update!(updated {
                additional: Value::Object(additional)
            })
            .await?;

            existing
        }
        None => {
            let customer_id = cart
                .customer_id
                .ok_or_else(|| laravel::Error::msg("a guest cart has no wishlist to move the item to"))?;

            let mut additional = match &cart_item.additional {
                Some(Value::Object(additional)) => additional.clone(),
                _ => Map::new(),
            };
            additional.insert("quantity".into(), json!(quantity));

            create!(Wishlist {
                channel_id: cart.channel_id,
                customer_id: customer_id,
                product_id: cart_item.product_id,
                additional: Value::Object(additional),
            })
            .await?
        }
    };

    cart_item.clone().delete().await?;

    Ok(wishlist_item)
}

/// Port of `Cart::cartItemQuantityPayload` written to the item.
async fn cart_item_quantity_update(mut item: CartItem, quantity: u32) -> laravel::Result<CartItem> {
    let core = core::load().await?;
    let qty = f64::from(quantity);

    let base_price = float(&item.base_price);
    let base_price_incl_tax = float(&item.base_price_incl_tax);
    let weight = float(&item.weight);

    let mut additional = match &item.additional {
        Some(Value::Object(additional)) => additional.clone(),
        _ => Map::new(),
    };
    additional.insert("quantity".into(), json!(quantity));

    update!(item {
        quantity: quantity,
        total: decimal(core.convert_price(base_price * qty, None).await?),
        total_incl_tax: decimal(core.convert_price(base_price_incl_tax * qty, None).await?),
        base_total: decimal(base_price * qty),
        base_total_incl_tax: decimal(base_price_incl_tax * qty),
        total_weight: decimal(weight * qty),
        base_total_weight: decimal(weight * qty),
        additional: Value::Object(additional),
    })
    .await?;

    Ok(item)
}

/// Port of `Cart::refreshItemPrice`: reprice the item at the base price.
async fn refresh_item_price(mut item: CartItem, base_price: f64, price: f64) -> laravel::Result<CartItem> {
    let qty = f64::from(item.quantity);
    let total = core::load().await?.convert_price(base_price * qty, None).await?;
    let base_total = base_price * qty;

    update!(item {
        price: decimal(price),
        price_incl_tax: decimal(price),
        base_price: decimal(base_price),
        base_price_incl_tax: decimal(base_price),
        total: decimal(total),
        total_incl_tax: decimal(total),
        base_total: decimal(base_total),
        base_total_incl_tax: decimal(base_total),
    })
    .await?;

    Ok(item)
}

/// `$this->cartItemRepository->create(array_merge($cartProduct, ['cart_id' => $cartId]))`.
async fn create_cart_item(cart_product: &Value, cart_id: u32) -> laravel::Result<CartItem> {
    let now = laravel::now();
    let values = cart_item_columns(cart_product)
        .set("cart_id", cart_id)
        .set("created_at", now.clone())
        .set("updated_at", now);

    let id = db::table("cart_items").insert_get_id(values, "id").await?;

    let cart_item = CartItem::query()
        .find_or_fail(u32::try_from(id).unwrap_or_default())
        .await?;

    // The repository creates the row through Eloquent, so the model's `created` event fires.
    laravel::event::dispatch(Created {
        model: cart_item.clone(),
    })
    .await?;

    Ok(cart_item)
}

/// `$this->cartItemRepository->update($cartProduct, $id)`.
async fn update_cart_item(mut cart_item: CartItem, cart_product: &Value) -> laravel::Result<CartItem> {
    db::table("cart_items")
        .filter(col("id").eq(cart_item.id))
        .update(cart_item_columns(cart_product).set("updated_at", laravel::now()))
        .await?;

    cart_item.refresh().await?;

    Ok(cart_item)
}

/// The cart line's attributes that are `cart_items` columns.
fn cart_item_columns(cart_product: &Value) -> Values {
    CART_ITEM_COLUMNS
        .iter()
        .filter_map(|column| cart_product.get(*column).map(|value| (*column, value)))
        .fold(Values::new(), |values, (column, value)| {
            values.set(column, sql_value(value))
        })
}

/// `['error_code' => $code, 'message' => $message]`.
fn error(code: &str, message: String) -> Map<String, Value> {
    let mut error = Map::new();

    error.insert("error_code".into(), code.into());
    error.insert("message".into(), message.into());

    error
}

/// `(int) $value`.
fn php_int(value: &Value) -> u32 {
    to_number(value).map_or(0, |number| number.trunc().max(0.0) as u32)
}

/// The totals `resetTotals`, `sumItemTotals`, `applySelectedShippingRate` and `roundTotals` work
/// out for a cart.
struct Totals {
    sub_total: f64,
    base_sub_total: f64,
    sub_total_incl_tax: f64,
    base_sub_total_incl_tax: f64,
    grand_total: f64,
    base_grand_total: f64,
    tax_total: f64,
    base_tax_total: f64,
    discount_amount: f64,
    base_discount_amount: f64,
    shipping_amount: f64,
    base_shipping_amount: f64,
    shipping_amount_incl_tax: f64,
    base_shipping_amount_incl_tax: f64,
    items_qty: f64,
    items_count: i32,
}

impl Totals {
    async fn of(cart: &CartModel) -> laravel::Result<Self> {
        let mut totals = Totals {
            sub_total: 0.0,
            base_sub_total: 0.0,
            sub_total_incl_tax: 0.0,
            base_sub_total_incl_tax: 0.0,
            grand_total: 0.0,
            base_grand_total: 0.0,
            tax_total: 0.0,
            base_tax_total: 0.0,
            discount_amount: 0.0,
            base_discount_amount: 0.0,
            shipping_amount: 0.0,
            base_shipping_amount: 0.0,
            shipping_amount_incl_tax: 0.0,
            base_shipping_amount_incl_tax: 0.0,
            items_qty: 0.0,
            items_count: 0,
        };

        let items = cart.items().order_by(CartItem::id).get().await?;

        for item in &items {
            totals.discount_amount += float(&item.discount_amount);
            totals.base_discount_amount += float(&item.base_discount_amount);

            totals.tax_total += float_or_zero(item.tax_amount.as_ref());
            totals.base_tax_total += float_or_zero(item.base_tax_amount.as_ref());

            totals.sub_total += float(&item.total);
            totals.base_sub_total += float(&item.base_total);

            totals.sub_total_incl_tax += float(&item.total_incl_tax);
            totals.base_sub_total_incl_tax += float(&item.base_total_incl_tax);

            totals.items_qty += f64::from(item.quantity);
        }

        totals.items_count = i32::try_from(items.len()).unwrap_or(i32::MAX);

        totals.grand_total = totals.sub_total + totals.tax_total - totals.discount_amount;
        totals.base_grand_total = totals.base_sub_total + totals.base_tax_total - totals.base_discount_amount;

        if let Some(shipping) = cart.selected_shipping_rate().await? {
            let price = shipping.price.unwrap_or_default();
            let base_price = shipping.base_price.unwrap_or_default();

            totals.tax_total += float(&shipping.tax_amount);
            totals.base_tax_total += float(&shipping.base_tax_amount);

            totals.shipping_amount = price;
            totals.base_shipping_amount = base_price;

            totals.shipping_amount_incl_tax = float(&shipping.price_incl_tax);
            totals.base_shipping_amount_incl_tax = float(&shipping.base_price_incl_tax);

            totals.grand_total += float(&shipping.tax_amount) + price - float(&shipping.discount_amount);
            totals.base_grand_total +=
                float(&shipping.base_tax_amount) + base_price - float(&shipping.base_discount_amount);

            totals.discount_amount += float(&shipping.discount_amount);
            totals.base_discount_amount += float(&shipping.base_discount_amount);
        }

        totals.discount_amount = php::round(totals.discount_amount, 2);
        totals.base_discount_amount = php::round(totals.base_discount_amount, 2);

        totals.sub_total = php::round(totals.sub_total, 2);
        totals.base_sub_total = php::round(totals.base_sub_total, 2);

        totals.sub_total_incl_tax = php::round(totals.sub_total_incl_tax, 2);
        totals.base_sub_total_incl_tax = php::round(totals.base_sub_total_incl_tax, 2);

        totals.grand_total = php::round(totals.grand_total, 2);
        totals.base_grand_total = php::round(totals.base_grand_total, 2);

        Ok(totals)
    }
}
