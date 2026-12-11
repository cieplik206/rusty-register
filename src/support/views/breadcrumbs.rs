//! `Breadcrumbs::view('shop::partials.breadcrumbs', $name, $entity)`: the storefront's trails, as
//! `packages/Webkul/Shop/src/Routes/breadcrumbs.php` registers them with Diglactic Breadcrumbs.

use minijinja::value::Value;
use minijinja::{Error, ErrorKind};
use serde_json::json;

use super::display;
use crate::support::routes::{self, Param};
use crate::support::translator::trans;

/// The trail named `name`, each crumb a `{title, url}`.
pub fn breadcrumbs_trail(name: &str, entity: Option<Value>) -> Result<Value, Error> {
    let entity = entity.filter(|entity| !entity.is_undefined() && !entity.is_none());
    let mut trail = Vec::new();

    push_trail(&mut trail, name, entity.as_ref()).map_err(|error| Error::new(ErrorKind::InvalidOperation, error))?;

    Ok(Value::from_serialize(trail))
}

fn crumb(title: String, url: Option<String>) -> serde_json::Value {
    json!({ "title": title, "url": url })
}

fn url(name: &str, params: Vec<Param>) -> Result<Option<String>, String> {
    routes::url(name, params).map(Some).map_err(|error| error.to_string())
}

fn entity_attribute(entity: Option<&Value>, attribute: &str) -> String {
    entity
        .and_then(|entity| entity.get_attr(attribute).ok())
        .filter(|value| !value.is_undefined() && !value.is_none())
        .map(|value| display(&value))
        .unwrap_or_default()
}

fn push_trail(trail: &mut Vec<serde_json::Value>, name: &str, entity: Option<&Value>) -> Result<(), String> {
    let t = |key: &str| trans(key, &[]);

    match name {
        "home" => trail.push(crumb(
            t("shop::app.customers.account.home"),
            url("shop.home.index", vec![])?,
        )),
        "account" => {
            push_trail(trail, "home", None)?;
            trail.push(crumb(
                t("shop::app.layouts.my-account"),
                url("shop.customers.account.profile.index", vec![])?,
            ));
        }
        "profile" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.profile"),
                url("shop.customers.account.profile.index", vec![])?,
            ));
        }
        "profile.edit" => {
            push_trail(trail, "profile", None)?;
            trail.push(crumb(
                t("shop::app.customers.account.profile.edit.edit"),
                url("shop.customers.account.profile.index", vec![])?,
            ));
        }
        "addresses" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.address"),
                url("shop.customers.account.addresses.index", vec![])?,
            ));
        }
        "addresses.create" => {
            push_trail(trail, "addresses", None)?;
            trail.push(crumb(
                t("shop::app.customers.account.addresses.index.add-address"),
                url("shop.customers.account.addresses.create", vec![])?,
            ));
        }
        "addresses.edit" => {
            push_trail(trail, "addresses", None)?;
            trail.push(crumb(
                t("shop::app.customers.account.addresses.index.edit"),
                url(
                    "shop.customers.account.addresses.edit",
                    vec![Param::Positional(entity_attribute(entity, "id"))],
                )?,
            ));
        }
        "orders" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.orders"),
                url("shop.customers.account.orders.index", vec![])?,
            ));
        }
        "orders.view" => {
            push_trail(trail, "orders", None)?;
            trail.push(crumb(
                t("shop::app.customers.account.orders.view.title"),
                url(
                    "shop.customers.account.orders.view",
                    vec![Param::Positional(entity_attribute(entity, "id"))],
                )?,
            ));
        }
        "downloadable-products" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.downloadable-products"),
                url("shop.customers.account.downloadable_products.index", vec![])?,
            ));
        }
        "reviews" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.reviews"),
                url("shop.customers.account.reviews.index", vec![])?,
            ));
        }
        "wishlist" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.layouts.wishlist"),
                url("shop.customers.account.wishlist.index", vec![])?,
            ));
        }
        "cart" => {
            push_trail(trail, "home", None)?;
            trail.push(crumb(
                t("shop::app.checkout.cart.index.cart"),
                url("shop.checkout.cart.index", vec![])?,
            ));
        }
        "checkout" => {
            push_trail(trail, "cart", None)?;
            trail.push(crumb(
                t("shop::app.checkout.onepage.index.checkout"),
                url("shop.checkout.onepage.index", vec![])?,
            ));
        }
        "compare" => {
            push_trail(trail, "home", None)?;
            trail.push(crumb(
                t("shop::app.compare.product-compare"),
                url("shop.compare.index", vec![])?,
            ));
        }
        "product" => {
            push_trail(trail, "home", None)?;
            trail.push(crumb(
                entity_attribute(entity, "name"),
                url(
                    "shop.product_or_category.index",
                    vec![Param::Positional(entity_attribute(entity, "url_key"))],
                )?,
            ));
        }
        "rma" => {
            push_trail(trail, "account", None)?;
            trail.push(crumb(
                t("shop::app.rma.customer-rma-index.heading"),
                url("shop.customers.account.rma.index", vec![])?,
            ));
        }
        "rma.create" => {
            push_trail(trail, "rma", None)?;
            trail.push(crumb(
                t("shop::app.rma.customer.create.heading"),
                url("shop.customers.account.rma.create", vec![])?,
            ));
        }
        "rma.view" => {
            push_trail(trail, "rma", None)?;
            trail.push(crumb(
                t("shop::app.rma.customer.create.view"),
                url("shop.customers.account.rma.index", vec![])?,
            ));
        }
        "account.eu-withdrawal.create" => {
            push_trail(trail, "orders", None)?;
            trail.push(crumb(t("shop::app.eu-withdrawal.form.heading"), None));
        }
        "account.eu-withdrawal.show" => {
            push_trail(trail, "orders", None)?;
            trail.push(crumb(t("shop::app.eu-withdrawal.confirmation.page-title"), None));
        }
        other => return Err(format!("Breadcrumb not found with name \"{other}\"")),
    }

    Ok(())
}
