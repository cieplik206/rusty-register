//! Port of `packages/Webkul/Payment/src/Payment.php` (the `Payment` facade) and of the methods
//! `config('payment_methods')` lists that have no package of their own here: `CashOnDelivery`,
//! `MoneyTransfer`, PayPal's `Standard` and `SmartButton`, and `Webkul\PhonePe\Payment\PhonePe`.

use serde_json::{Value, json};

use super::pay_glocal::PayGlocal;
use super::pay_u::PayU;
use super::razorpay::RazorpayPayment;
use super::stripe::Stripe;
use super::{config_data, config_string, image_or_asset, is_active, route};
use crate::checkout::cart::Cart;
use crate::models::checkout::Cart as CartModel;
use crate::models::product::Product;
use crate::product::data::is_empty;
use crate::product::types;
use crate::support::core::config;

/// `config('payment_methods')`'s codes, in the order the file declares them.
const METHOD_CODES: [&str; 9] = [
    "stripe",
    "razorpay",
    "phonepe",
    "paypal_smart_button",
    "paypal_standard",
    "cashondelivery",
    "moneytransfer",
    "payu",
    "payglocal",
];

/// A method of `config('payment_methods')`, as `app($paymentMethodConfig['class'])` builds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Stripe,
    Razorpay,
    PhonePe,
    PaypalSmartButton,
    PaypalStandard,
    CashOnDelivery,
    MoneyTransfer,
    PayU,
    PayGlocal,
}

impl Method {
    /// The method `config('payment_methods.{code}.class')` names.
    pub fn from_code(code: &str) -> Option<Self> {
        config::get(&format!("payment_methods.{code}.class"))?;

        Some(match code {
            "stripe" => Self::Stripe,
            "razorpay" => Self::Razorpay,
            "phonepe" => Self::PhonePe,
            "paypal_smart_button" => Self::PaypalSmartButton,
            "paypal_standard" => Self::PaypalStandard,
            "cashondelivery" => Self::CashOnDelivery,
            "moneytransfer" => Self::MoneyTransfer,
            "payu" => Self::PayU,
            "payglocal" => Self::PayGlocal,
            _ => return None,
        })
    }

    /// `getCode()`.
    pub fn code(self) -> &'static str {
        match self {
            Self::Stripe => Stripe.code(),
            Self::Razorpay => RazorpayPayment.code(),
            Self::PhonePe => "phonepe",
            Self::PaypalSmartButton => "paypal_smart_button",
            Self::PaypalStandard => "paypal_standard",
            Self::CashOnDelivery => "cashondelivery",
            Self::MoneyTransfer => "moneytransfer",
            Self::PayU => PayU.code(),
            Self::PayGlocal => PayGlocal.code(),
        }
    }

    /// `isAvailable()` for the visitor's cart.
    pub async fn is_available(self, cart: &Cart) -> laravel::Result<bool> {
        match self {
            Self::Stripe => Stripe.is_available().await,
            Self::Razorpay => RazorpayPayment.is_available().await,
            Self::PayU => PayU.is_available().await,
            Self::PayGlocal => PayGlocal.is_available().await,
            Self::PhonePe => Ok(is_active(self.code()).await? && phone_pe_has_valid_credentials().await?),
            Self::CashOnDelivery => Ok(is_active(self.code()).await?
                && match cart.get_cart().await? {
                    Some(model) => has_only_stockable_items(&model).await?,
                    None => false,
                }),
            Self::PaypalSmartButton | Self::PaypalStandard | Self::MoneyTransfer => is_active(self.code()).await,
        }
    }

    /// `getTitle()`.
    pub async fn title(self) -> laravel::Result<Value> {
        Ok(match self {
            Self::Stripe => json!(Stripe.title().await?),
            Self::Razorpay => json!(RazorpayPayment.title().await?),
            Self::PayU => json!(PayU.title().await?),
            Self::PayGlocal => json!(PayGlocal.title().await?),
            _ => config_data(self.code(), "title").await?,
        })
    }

    /// `getDescription()`.
    pub async fn description(self) -> laravel::Result<Value> {
        Ok(match self {
            Self::Stripe => json!(Stripe.description().await?),
            Self::Razorpay => json!(RazorpayPayment.description().await?),
            Self::PayU => json!(PayU.description().await?),
            Self::PayGlocal => json!(PayGlocal.description().await?),
            _ => config_data(self.code(), "description").await?,
        })
    }

    /// `getImage()`.
    pub async fn image(self) -> laravel::Result<Value> {
        Ok(match self {
            Self::Stripe => json!(Stripe.image().await?),
            Self::Razorpay => json!(RazorpayPayment.image().await?),
            Self::PayU => json!(PayU.image().await?),
            Self::PayGlocal => json!(PayGlocal.image().await?),
            Self::PhonePe => json!(image_or_asset(self.code(), "images/phonepe.png").await?),
            Self::PaypalSmartButton | Self::PaypalStandard => {
                json!(image_or_asset(self.code(), "images/paypal.png").await?)
            }
            Self::CashOnDelivery => json!(image_or_asset(self.code(), "images/cash-on-delivery.png").await?),
            Self::MoneyTransfer => json!(image_or_asset(self.code(), "images/money-transfer.png").await?),
        })
    }

    /// `getSortOrder()`.
    pub async fn sort_order(self) -> laravel::Result<Value> {
        config_data(self.code(), "sort").await
    }

    /// `getRedirectUrl()`: where the shopper goes to pay, `None` for a method paid on delivery,
    /// by transfer or in the page.
    pub fn redirect_url(self) -> laravel::Result<Option<String>> {
        Ok(match self {
            Self::Stripe => Some(Stripe.redirect_url()?),
            Self::Razorpay => Some(RazorpayPayment.redirect_url()?),
            Self::PayU => Some(PayU.redirect_url()?),
            Self::PayGlocal => Some(PayGlocal.redirect_url()?),
            Self::PhonePe => Some(route("phonepe.redirect")?),
            Self::PaypalStandard => Some(route("paypal.standard.redirect")?),
            Self::PaypalSmartButton | Self::CashOnDelivery | Self::MoneyTransfer => None,
        })
    }

    /// `getAdditionalDetails()`: the instructions (the mailing address for a money transfer) the
    /// order page shows under the method.
    pub async fn additional_details(self) -> laravel::Result<Option<(String, String)>> {
        let (field, title) = match self {
            Self::MoneyTransfer => (
                "mailing_address",
                "admin::app.configuration.index.sales.payment-methods.mailing-address",
            ),
            _ => (
                "instructions",
                "admin::app.configuration.index.sales.payment-methods.instructions",
            ),
        };

        if is_empty(&config_data(self.code(), field).await?) {
            return Ok(None);
        }

        Ok(config_string(self.code(), field)
            .await?
            .map(|value| (crate::support::translator::trans(title, &[]), value)))
    }
}

/// `Payment::getSupportedPaymentMethods()`: `['payment_methods' => getPaymentMethods()]`.
pub async fn get_supported_payment_methods(cart: &Cart) -> laravel::Result<Value> {
    Ok(json!({ "payment_methods": get_payment_methods(cart).await? }))
}

/// `Payment::getPaymentMethods()`: each available method, by its sort order.
pub async fn get_payment_methods(cart: &Cart) -> laravel::Result<Vec<Value>> {
    let mut methods = Vec::new();

    for method in METHOD_CODES.iter().filter_map(|code| Method::from_code(code)) {
        if !method.is_available(cart).await? {
            continue;
        }

        methods.push(json!({
            "method": method.code(),
            "method_title": method.title().await?,
            "description": method.description().await?,
            "sort": method.sort_order().await?,
            "image": method.image().await?,
        }));
    }

    for gateway in super::gateways::all() {
        if !gateway.is_available(cart).await? {
            continue;
        }

        let listing = gateway.listing().await?;

        methods.push(json!({
            "method": gateway.code(),
            "method_title": listing.title,
            "description": listing.description,
            "sort": listing.sort,
            "image": listing.image,
        }));
    }

    methods.sort_by(|a, b| {
        let sort = |method: &Value| crate::product::data::to_number(&method["sort"]).unwrap_or(0.0);
        sort(a).partial_cmp(&sort(b)).unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(methods)
}

/// `Payment::getRedirectUrl($cart)`: the redirect of the cart's payment method.
pub async fn get_redirect_url(cart: &CartModel) -> laravel::Result<Option<String>> {
    let Some(payment) = cart.payment().first().await? else {
        return Ok(None);
    };

    match Method::from_code(&payment.method) {
        Some(method) => method.redirect_url(),
        None => Ok(None),
    }
}

/// `Payment::getAdditionalDetails($code)`.
pub async fn get_additional_details(code: &str) -> laravel::Result<Option<(String, String)>> {
    match Method::from_code(code) {
        Some(method) => method.additional_details().await,
        None => Ok(None),
    }
}

/// `PhonePe::hasValidCredentials`: a merchant id, client secret and client id are set.
async fn phone_pe_has_valid_credentials() -> laravel::Result<bool> {
    for field in ["merchant_id", "client_secret", "client_id"] {
        if is_empty(&config_data("phonepe", field).await?) {
            return Ok(false);
        }
    }

    Ok(true)
}

/// Port of `Webkul\Checkout\Models\Cart::hasOnlyStockableItems`.
pub async fn has_only_stockable_items(cart: &CartModel) -> laravel::Result<bool> {
    for item in cart.items().get().await? {
        let Some(product) = Product::find(item.product_id).await? else {
            return Ok(false);
        };
        if !types::is_stockable(&product.r#type) {
            return Ok(false);
        }
    }

    Ok(true)
}
