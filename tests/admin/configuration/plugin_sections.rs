//! The sections payment packages add to `config('core')` from their providers' `boot`, as the
//! cash on delivery and money transfer plugins add theirs: the field index of `config('core')`
//! follows the application that reads it, even after another application of the process (one
//! without payment packages) indexed the sections on disk first.

use app::support::core::{self, config};
use laravel::container::{Container, Registrar};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use crate::support::{admin_session, assert_see_text, login_as_admin, route_with};

const KEY: &str = "admin::app.configuration.index.sales.payment-methods";

/// A package adding the admin section `sales.payment_methods.<code>` from its provider's `boot`.
struct SectionPackage {
    code: &'static str,
    name: &'static str,
    instructions_field: &'static str,
    instructions_title: &'static str,
    default_title: &'static str,
}

impl SectionPackage {
    fn section(&self) -> Value {
        json!({
            "key": format!("sales.payment_methods.{}", self.code),
            "name": format!("{KEY}.{}", self.name),
            "info": format!("{KEY}.{}-info", self.name),
            "sort": 9,
            "fields": [
                {
                    "name": "title",
                    "title": format!("{KEY}.title"),
                    "type": "text",
                    "default": self.default_title,
                    "channel_based": true,
                    "locale_based": true,
                },
                {
                    "name": self.instructions_field,
                    "title": self.instructions_title,
                    "type": "textarea",
                    "channel_based": true,
                    "locale_based": true,
                },
                {
                    "name": "active",
                    "title": format!("{KEY}.status"),
                    "type": "boolean",
                    "default": true,
                    "channel_based": true,
                    "locale_based": false,
                },
            ],
        })
    }
}

impl laravel::foundation::ServiceProvider for SectionPackage {
    fn register(&self, _app: &mut Registrar) {}

    async fn boot(&self, _app: &Container) -> laravel::Result<()> {
        let mut sections = config::get("core").cloned().unwrap_or_else(|| json!([]));
        sections
            .as_array_mut()
            .expect("config('core') is a list of sections")
            .push(self.section());
        config::set("core", sections);

        Ok(())
    }
}

const FIRST: SectionPackage = SectionPackage {
    code: "contract_first",
    name: "cash-on-delivery",
    instructions_field: "instructions",
    instructions_title: "admin::app.configuration.index.sales.payment-methods.instructions",
    default_title: "First default",
};

const SECOND: SectionPackage = SectionPackage {
    code: "contract_second",
    name: "money-transfer",
    instructions_field: "mailing_address",
    instructions_title: "admin::app.configuration.index.sales.payment-methods.mailing-address",
    default_title: "Second default",
};

fn app_with_sections() -> Application {
    app::testing::configure()
        .with_providers(|providers| {
            providers.add(FIRST);
            providers.add(SECOND);
        })
        .create()
}

#[laravel::test(app = app_with_sections)]
async fn should_index_the_sections_two_packages_add_after_an_application_without_them(
    _app: Application,
) -> laravel::Result<()> {
    // An application of the same process without payment packages indexes `config('core')`
    // first: it knows no such section, and the sections on disk.
    let bare = app::testing::create();
    bare.scope(async || {
        assert!(config::field("sales.payment_methods.contract_first.title").is_none());
        assert!(config::field("sales.carriers.flatrate.title").is_some());
    })
    .await;

    for package in [FIRST, SECOND] {
        let code = format!("sales.payment_methods.{}.title", package.code);

        assert_eq!(
            config::field(&code).map(|field| field["default"].clone()),
            Some(json!(package.default_title)),
            "{code} is indexed",
        );
        assert!(
            config::field(&format!(
                "sales.payment_methods.{}.{}",
                package.code, package.instructions_field
            ))
            .is_some()
        );
        assert_eq!(config::default_value(&code), json!(package.default_title));
        assert_eq!(core::load().await?.config_data(&code), json!(package.default_title));
    }

    // The sections on disk stay indexed beside them.
    assert!(config::field("sales.carriers.flatrate.title").is_some());

    // And the application without packages still knows none of them.
    bare.scope(async || {
        assert!(config::field("sales.payment_methods.contract_second.title").is_none());
    })
    .await;

    Ok(())
}

#[laravel::test(app = app_with_sections)]
async fn should_show_the_package_sections_with_their_translated_names(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let page = app
        .get(route_with(
            "admin.configuration.index",
            vec!["sales".into(), "payment_methods".into()],
        ))
        .with_session(admin_session(&admin))
        .await;

    page.assert_ok();
    for text in ["Cash On Delivery", "Money Transfer", "Instructions", "Send Check to"] {
        assert_see_text(&page, text);
    }

    Ok(())
}
