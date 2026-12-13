//! The shipping carriers of `packages/Webkul/Shipping/src/Carriers`.

use crate::checkout::cart::Cart;
use crate::checkout::decimal;
use crate::models::checkout::{CartItem, CartShippingRate};
use crate::models::product::Product;
use crate::product::data::to_number;
use crate::product::types;
use crate::support::core;

/// Port of `Webkul\Shipping\Carriers\AbstractShipping`: a carrier configured under
/// `sales.carriers.{code}`.
pub struct Carrier {
    code: String,
}

impl Carrier {
    /// The carrier of the code.
    pub fn new(code: &str) -> Self {
        Self { code: code.to_owned() }
    }

    /// Port of `AbstractShipping::isAvailable`: whether the carrier is switched on.
    pub async fn is_available(&self) -> laravel::Result<bool> {
        let core = core::load().await?;
        Ok(core::config::is_truthy(&core.config_data_in(
            &format!("sales.carriers.{}.active", self.code),
            core.current_channel_code(),
            None,
        )))
    }

    /// Port of `AbstractShipping::getMethod`: `{code}_{code}`.
    pub fn method(&self) -> String {
        format!("{0}_{0}", self.code)
    }

    /// Port of `AbstractShipping::getConfigData`, as text.
    pub async fn config_str(&self, field: &str) -> laravel::Result<String> {
        let core = core::load().await?;
        Ok(core::config::display(&core.config_data_in(
            &format!("sales.carriers.{}.{field}", self.code),
            core.current_channel_code(),
            None,
        )))
    }

    /// A rate of the carrier at no charge, titled as configured (`new CartShippingRate`).
    pub async fn rate(&self) -> laravel::Result<CartShippingRate> {
        let title = self.config_str("title").await?;

        Ok(CartShippingRate {
            id: 0,
            carrier: self.code.clone(),
            carrier_title: title.clone(),
            method: self.method(),
            method_title: title,
            method_description: Some(self.config_str("description").await?),
            price: Some(0.0),
            base_price: Some(0.0),
            discount_amount: decimal(0.0),
            base_discount_amount: decimal(0.0),
            tax_percent: decimal(0.0),
            tax_amount: decimal(0.0),
            base_tax_amount: decimal(0.0),
            price_incl_tax: decimal(0.0),
            base_price_incl_tax: decimal(0.0),
            applied_tax_rate: None,
            is_calculate_tax: true,
            cart_address_id: None,
            created_at: None,
            updated_at: None,
            cart_id: None,
            cart: Default::default(),
            cart_address: Default::default(),
            // The models have no unsaved constructor; `new CartShippingRate` is a row not yet written.
            __connection: Default::default(),
        })
    }
}

/// Port of `Webkul\Shipping\Carriers\FlatRate`: a fixed rate per unit shipped or per order.
pub struct FlatRate;

impl FlatRate {
    /// Port of `Webkul\Shipping\Carriers\FlatRate::calculate`: the rate for the cart, `None` while
    /// the carrier is switched off.
    pub async fn calculate(&self, cart: &Cart) -> laravel::Result<Option<CartShippingRate>> {
        let carrier = Carrier::new("flatrate");

        if !carrier.is_available().await? {
            return Ok(None);
        }

        let core = core::load().await?;
        let default_rate = to_number(&core.config_data_in(
            "sales.carriers.flatrate.default_rate",
            core.current_channel_code(),
            None,
        ))
        .ok_or_else(|| laravel::Error::msg("Missing flat rate"))?;

        let mut rate = carrier.rate().await?;
        let mut price = 0.0;
        let mut base_price = 0.0;

        if carrier.config_str("type").await? == "per_unit" {
            let items = match cart.get_cart().await? {
                Some(cart) => cart.items().order_by(CartItem::id).get().await?,
                None => Vec::new(),
            };

            for item in items {
                let stockable = match Product::find(item.product_id).await? {
                    Some(product) => types::is_stockable(&product.r#type),
                    None => false,
                };

                if stockable {
                    price += core.convert_price(default_rate, None).await? * f64::from(item.quantity);
                    base_price += default_rate * f64::from(item.quantity);
                }
            }
        } else {
            price = core.convert_price(default_rate, None).await?;
            base_price = default_rate;
        }

        rate.price = Some(price);
        rate.base_price = Some(base_price);

        Ok(Some(rate))
    }
}

/// Port of `Webkul\Shipping\Carriers\Free`: shipping at no charge.
pub struct Free;

impl Free {
    /// Port of `Webkul\Shipping\Carriers\Free::calculate`: the rate for the cart, `None` while the
    /// carrier is switched off.
    pub async fn calculate(&self, cart: &Cart) -> laravel::Result<Option<CartShippingRate>> {
        let _ = cart;
        let carrier = Carrier::new("free");

        if !carrier.is_available().await? {
            return Ok(None);
        }

        Ok(Some(carrier.rate().await?))
    }
}
