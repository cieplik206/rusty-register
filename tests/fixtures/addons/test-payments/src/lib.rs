//! Test Payments, a test add-on: two manual payment methods, `cashondelivery` and
//! `moneytransfer`, written against the core's payment contract the way the public
//! `rusty-register-cash-on-delivery` and `rusty-register-money-transfer` plugins are. The
//! testbench, the starter check and the end-to-end suites install it so a store can take orders;
//! the core's own suites compile this file as a module. It is not a payment plugin for shops.
//!
//! What the contract asks of a manual method, and what this add-on does:
//!
//! - `register`: the method in [`rusty_register::payment::gateways`], the only source of what a
//!   cart may pay with.
//! - `boot`: its metadata, `payment_methods.<code>`, through
//!   [`rusty_register::support::core::config::set`]: `title`, `offline: true`,
//!   `instructions_field` and `instructions_title`, without a `class`.
//! - [`Gateway::checkout_redirect`]: the standard confirmation, `shop.checkout.onepage.success`;
//!   checkout flashes the order for it.
//!
//! Its settings are the usual `sales.payment_methods.<code>.*` fields: `active` (on unless set
//! to off), `title`, `description`, `sort` and the instructions field.

use std::sync::Arc;

use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;
use rusty_register::checkout::cart::Cart;
use rusty_register::models::sales::Order;
use rusty_register::payment::gateways::{self, Gateway, GatewayFuture, Listing};
use rusty_register::payment::methods::has_only_stockable_items;
use rusty_register::support::core::{self, config};
use serde_json::{Value, json};

/// The code of the method paid on delivery.
pub const CASH_ON_DELIVERY: &str = "cashondelivery";

/// The code of the method paid by bank transfer or cheque.
pub const MONEY_TRANSFER: &str = "moneytransfer";

/// One manual method.
pub struct ManualMethod {
    code: &'static str,
    title: &'static str,
    sort: i64,
    /// The field of `sales.payment_methods.<code>` the shopper's instructions are in.
    instructions_field: &'static str,
    /// The translation key the instructions are titled with.
    instructions_title: &'static str,
    /// Paid when the goods arrive: a cart with an item that isn't shipped can't use it.
    stockable_only: bool,
}

impl ManualMethod {
    /// Cash on delivery: carts whose every item is shipped.
    #[must_use]
    pub const fn cash_on_delivery() -> Self {
        Self {
            code: CASH_ON_DELIVERY,
            title: "Cash On Delivery",
            sort: 7,
            instructions_field: "instructions",
            instructions_title: "admin::app.configuration.index.sales.payment-methods.instructions",
            stockable_only: true,
        }
    }

    /// Money transfer: any cart.
    #[must_use]
    pub const fn money_transfer() -> Self {
        Self {
            code: MONEY_TRANSFER,
            title: "Money Transfer",
            sort: 8,
            instructions_field: "mailing_address",
            instructions_title: "admin::app.configuration.index.sales.payment-methods.mailing-address",
            stockable_only: false,
        }
    }

    /// The metadata the method declares under `payment_methods.<code>`.
    #[must_use]
    pub fn metadata(&self) -> Value {
        json!({
            "title": self.title,
            "offline": true,
            "instructions_field": self.instructions_field,
            "instructions_title": self.instructions_title,
        })
    }

    /// `sales.payment_methods.<code>.<field>`.
    async fn setting(&self, field: &str) -> laravel::Result<Value> {
        Ok(core::load()
            .await?
            .config_data(&format!("sales.payment_methods.{}.{field}", self.code)))
    }

    /// The setting as text, `default` when it is empty.
    async fn text(&self, field: &str, default: &str) -> laravel::Result<String> {
        let value = config::display(&self.setting(field).await?);

        Ok(if value.is_empty() { default.to_owned() } else { value })
    }
}

impl Gateway for ManualMethod {
    fn code(&self) -> &str {
        self.code
    }

    fn is_available<'a>(&'a self, cart: &'a Cart) -> GatewayFuture<'a, bool> {
        Box::pin(async move {
            let active = self.setting("active").await?;
            if !active.is_null() && !config::is_truthy(&active) {
                return Ok(false);
            }

            if !self.stockable_only {
                return Ok(true);
            }

            match cart.get_cart().await? {
                Some(model) => has_only_stockable_items(&model).await,
                None => Ok(false),
            }
        })
    }

    fn listing(&self) -> GatewayFuture<'_, Listing> {
        Box::pin(async move {
            let sort = config::display(&self.setting("sort").await?)
                .parse::<f64>()
                .map_or(self.sort, |sort| sort as i64);

            Ok(Listing {
                title: self.text("title", self.title).await?,
                description: self.text("description", self.title).await?,
                image: String::new(),
                sort,
            })
        })
    }

    fn checkout_redirect<'a>(&'a self, _order: &'a Order) -> GatewayFuture<'a, String> {
        Box::pin(async move { rusty_register::support::routes::url("shop.checkout.onepage.success", Vec::new()) })
    }
}

/// Installs both methods.
pub struct TestPaymentsServiceProvider;

impl TestPaymentsServiceProvider {
    fn methods() -> [ManualMethod; 2] {
        [ManualMethod::cash_on_delivery(), ManualMethod::money_transfer()]
    }
}

impl ServiceProvider for TestPaymentsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        for method in Self::methods() {
            gateways::register(app, Arc::new(method));
        }
    }

    async fn boot(&self, _app: &Container) -> laravel::Result<()> {
        for method in Self::methods() {
            config::set(&format!("payment_methods.{}", method.code), method.metadata());
        }

        Ok(())
    }
}
