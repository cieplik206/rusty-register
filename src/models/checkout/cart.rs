//! Port of `packages/Webkul/Checkout/src/Models/Cart.php`.

use laravel::model::{Faker, FillValue, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use super::{CartAddress, CartItem, CartPayment, CartShippingRate};
use crate::models::product::Product;
use crate::product::types;
use crate::support::core::{self, Core};
use crate::support::faker::{letters_only, safe_email};

#[model(table = "cart")]
pub struct Cart {
    pub id: u32,
    pub customer_email: Option<String>,
    pub customer_first_name: Option<String>,
    pub customer_last_name: Option<String>,
    pub shipping_method: Option<String>,
    pub coupon_code: Option<String>,
    #[default]
    pub is_gift: bool,
    pub items_count: Option<i32>,
    pub items_qty: Option<Decimal>,
    pub exchange_rate: Option<Decimal>,
    pub global_currency_code: Option<String>,
    pub base_currency_code: Option<String>,
    pub channel_currency_code: Option<String>,
    pub cart_currency_code: Option<String>,
    pub grand_total: Option<Decimal>,
    pub base_grand_total: Option<Decimal>,
    pub sub_total: Option<Decimal>,
    pub base_sub_total: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub base_tax_total: Option<Decimal>,
    pub discount_amount: Option<Decimal>,
    pub base_discount_amount: Option<Decimal>,
    #[default]
    pub shipping_amount: Decimal,
    #[default]
    pub base_shipping_amount: Decimal,
    #[default]
    pub shipping_amount_incl_tax: Decimal,
    #[default]
    pub base_shipping_amount_incl_tax: Decimal,
    #[default]
    pub sub_total_incl_tax: Decimal,
    #[default]
    pub base_sub_total_incl_tax: Decimal,
    pub checkout_method: Option<String>,
    pub is_guest: Option<bool>,
    pub is_active: Option<bool>,
    pub is_buy_now: Option<bool>,
    pub applied_cart_rule_ids: Option<String>,
    pub customer_id: Option<u32>,
    pub channel_id: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(filter = CartItem::parent_id.is_null())]
    pub items: HasMany<CartItem>,
    #[has_many]
    pub all_items: HasMany<CartItem>,
    #[has_many]
    pub addresses: HasMany<CartAddress>,
    #[has_one(filter = CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_BILLING))]
    pub billing_address: HasOne<Option<CartAddress>>,
    #[has_one(filter = CartAddress::address_type.eq(CartAddress::ADDRESS_TYPE_SHIPPING))]
    pub shipping_address: HasOne<Option<CartAddress>>,
    #[has_one]
    pub payment: HasOne<Option<CartPayment>>,
    #[has_many]
    pub shipping_rates: HasMany<CartShippingRate>,
}

impl Cart {
    /// `$cart->selected_shipping_rate`: the cart's shipping rate for its chosen shipping method.
    pub async fn selected_shipping_rate(&self) -> laravel::Result<Option<CartShippingRate>> {
        let Some(method) = &self.shipping_method else {
            return Ok(None);
        };

        CartShippingRate::query()
            .filter(CartShippingRate::cart_id.eq(self.id))
            .filter(CartShippingRate::method.eq(method.as_str()))
            .first()
            .await
    }
}

impl Cart {
    /// `hasOnlyStockableItems()`: every item's product keeps stock.
    pub async fn has_only_stockable_items(&self) -> laravel::Result<bool> {
        for item in self.items().get().await? {
            if let Some(product) = Product::find(item.product_id).await?
                && !types::is_stockable(&product.r#type)
            {
                return Ok(false);
            }
        }

        Ok(true)
    }

    /// Port of `Webkul\Checkout\Models\Cart::haveStockableItems`: whether an item's product ships.
    pub async fn have_stockable_items(&self) -> laravel::Result<bool> {
        for item in self.items().get().await? {
            if let Some(product) = Product::find(item.product_id).await?
                && types::is_stockable(&product.r#type)
            {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

/// Port of `packages/Webkul/Checkout/src/Database/Factories/CartFactory.php`.
#[factory(Cart)]
pub struct CartFactory;

impl CartFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Cart> {
        create!(Cart {
            channel_id: FromCore(|core| core.current_channel().map(|channel| channel.id)),
            global_currency_code: FromCore(|core| core.base_currency().map(|currency| currency.code.clone())),
            base_currency_code: FromCore(|core| core.base_currency().map(|currency| currency.code.clone())),
            channel_currency_code: FromCore(|core| {
                core.channel_base_currency_of_current()
                    .map(|currency| currency.code.clone())
            }),
            cart_currency_code: FromCore(|core| core.current_currency().map(|currency| currency.code.clone())),
            items_count: 1,
            is_guest: true,
            customer_email: safe_email(fake),
            customer_first_name: letters_only(&fake.first_name()),
            customer_last_name: letters_only(&fake.last_name()),
        })
    }
}

/// A value the definition reads from `core()`, which loads the channels and currencies first.
struct FromCore<T>(fn(&Core) -> Option<T>);

impl FillValue<u32> for FromCore<u32> {
    async fn fill(self) -> laravel::Result<u32> {
        let core = core::load().await?;
        (self.0)(&core).ok_or_else(|| laravel::Error::msg("core() has no current channel"))
    }
}

impl FillValue<Option<String>> for FromCore<String> {
    async fn fill(self) -> laravel::Result<Option<String>> {
        Ok((self.0)(&*core::load().await?))
    }
}
