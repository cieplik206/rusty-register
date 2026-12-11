//! The rest of `packages/Webkul/Checkout/src/Cart.php` the storefront's checkout calls: the
//! shipping and payment methods, moving wishlist items in, and whether the cart may check out.

use laravel::db;
use laravel::model::{create, update};
use serde_json::{Map, Value};

use super::cart::Cart;
use crate::customer::events::{WishlistItemDeleted, WishlistItemDeleting};
use crate::models::checkout::{Cart as CartModel, CartItem, CartPayment};
use crate::models::customer::Wishlist;
use crate::models::product::Product;
use crate::shipping;
use crate::support::core::{self, config::is_truthy};

impl Cart {
    /// Port of `Webkul\Checkout\Cart::saveShippingMethod`: choose a method the carriers offer.
    pub async fn save_shipping_method(&self, shipping_method_code: &str) -> laravel::Result<bool> {
        let Some(_) = self.get_cart().await? else {
            return Ok(false);
        };

        if !shipping::is_method_code_exists(self, shipping_method_code).await? {
            return Ok(false);
        }

        let Some(mut cart) = self.get_cart().await? else {
            return Ok(false);
        };

        update!(cart {
            shipping_method: Some(shipping_method_code.to_owned())
        })
        .await?;

        self.replace_held(cart);

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::savePaymentMethod`: the cart's payment, replaced by one of
    /// the method, titled as configured; `None` without a cart or a method.
    pub async fn save_payment_method(&self, params: &Value) -> laravel::Result<Option<CartPayment>> {
        let Some(cart) = self.get_cart().await? else {
            return Ok(None);
        };

        let method = match params.get("method") {
            Some(Value::String(method)) if !method.is_empty() => method.clone(),
            Some(Value::Number(number)) => number.to_string(),
            _ => return Ok(None),
        };

        let core = core::load().await?;
        let title = core.config_data(&format!("sales.payment_methods.{method}.title"));
        let title = match (title, crate::payment::gateways::find(&method)) {
            (Value::Null, Some(gateway)) => Some(gateway.listing().await?.title),
            (Value::Null, None) => None,
            (other, _) => Some(core::config::display(&other)),
        };

        let payment = db::transaction(async |_| {
            CartPayment::query()
                .filter(CartPayment::cart_id.eq(cart.id))
                .delete()
                .await?;

            create!(CartPayment {
                method: method.clone(),
                method_title: title.clone(),
                cart_id: Some(cart.id),
            })
            .await
        })
        .await?;

        Ok(Some(payment))
    }

    /// Port of `Webkul\Checkout\Cart::moveToCart`: the wishlist item added to the cart, and taken
    /// off the wishlist (`customer.wishlist.delete.*`); false when its type cannot move it.
    pub async fn move_to_cart(&self, wishlist_item: &Wishlist, quantity: u32) -> laravel::Result<bool> {
        let product = Product::find_or_fail(wishlist_item.product_id).await?;

        let additional = match wishlist_item.additional.clone() {
            Some(Value::Object(additional)) if !additional.is_empty() => additional,
            _ => {
                let mut additional = Map::new();
                additional.insert("product_id".into(), wishlist_item.product_id.into());
                additional
            }
        };

        // `canBeMovedFromWishlistToCart`: a configurable product needs its chosen variant.
        if product.r#type == "configurable" && !additional.contains_key("selected_configurable_option") {
            return Ok(false);
        }

        let mut data = additional;
        data.insert("quantity".into(), quantity.into());

        self.add_product(&product, Value::Object(data)).await?;

        WishlistItemDeleting {
            item_id: wishlist_item.id,
        }
        .dispatch()
        .await?;

        Wishlist::query()
            .filter(Wishlist::id.eq(wishlist_item.id))
            .delete()
            .await?;

        WishlistItemDeleted {
            item_id: wishlist_item.id,
        }
        .dispatch()
        .await?;

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Cart::hasError`.
    pub async fn has_error(&self) -> laravel::Result<bool> {
        Ok(!self.get_errors().await?.is_empty())
    }

    /// Port of `Webkul\Checkout\Cart::requiresSignInToCheckout`: a guest must sign in when guest
    /// checkout is off, the cart is gone, or it holds a downloadable or a product that needs an
    /// account.
    pub async fn requires_sign_in_to_checkout(&self, signed_in: bool) -> laravel::Result<bool> {
        if signed_in {
            return Ok(false);
        }

        let core = core::load().await?;
        if !is_truthy(&core.config_data("sales.checkout.shopping_cart.allow_guest_checkout")) {
            return Ok(true);
        }

        let Some(cart) = self.get_cart().await? else {
            return Ok(true);
        };

        Ok(has_downloadable_items(&cart).await? || !has_guest_checkout_items(&cart).await?)
    }
}

/// Port of `Webkul\Checkout\Models\Cart::hasDownloadableItems`.
pub async fn has_downloadable_items(cart: &CartModel) -> laravel::Result<bool> {
    Ok(cart
        .items()
        .get()
        .await?
        .iter()
        .any(|item| item.r#type.as_deref() == Some("downloadable")))
}

/// Port of `Webkul\Checkout\Models\Cart::hasGuestCheckoutItems`: every item's product allows
/// guest checkout.
pub async fn has_guest_checkout_items(cart: &CartModel) -> laravel::Result<bool> {
    for item in cart.items().get().await? {
        let item: CartItem = item;
        let Some(product) = Product::find(item.product_id).await? else {
            return Ok(false);
        };
        if !is_truthy(&product.attribute_value("guest_checkout").await?) {
            return Ok(false);
        }
    }

    Ok(true)
}
