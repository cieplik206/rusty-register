//! Port of `Webkul\Shop\Http\Controllers\WebMcpController`: the navigation targets of the WebMCP
//! tools the storefront layout declares (`components/layouts/webmcp`).

use laravel::model::create;
use laravel::prelude::*;
use laravel::str::Str;
use serde_json::{Map, json};

use super::input;
use crate::customer::events::{WishlistItemCreated, WishlistItemCreating};
use crate::http::auth::customer as auth;
use crate::models::customer::Wishlist;
use crate::models::product::Product;
use crate::product::{listing, repository};
use crate::support::core::{self, config::display};
use crate::support::routes::{self, Param};
use crate::support::translator::trans;

/// `shop.webmcp.product`: the page of the product the query names, else the search for it.
pub async fn product() -> laravel::Result<Redirect> {
    let query = query();

    if !query.is_empty()
        && let Some(product) = resolve_product(&query).await?
    {
        let url_key = display(&product.attribute_value("url_key").await?);

        return Ok(Redirect::to(routes::url(
            "shop.product_or_category.index",
            vec![url_key.into()],
        )?));
    }

    search(query)
}

/// `shop.webmcp.wishlist.add`: the product the query names added to the signed-in customer's
/// wishlist on the current channel, unless it is there already.
pub async fn add_to_wishlist(session: Session) -> laravel::Result<Redirect> {
    let Some(customer) = auth::user(&session).await? else {
        return routes::redirect("shop.customer.session.index");
    };

    let query = query();

    let product = if query.is_empty() {
        None
    } else {
        resolve_product(&query).await?
    };

    let Some(product) = product else {
        session.flash(
            "warning",
            trans("shop::app.customers.account.wishlist.product-removed", &[]),
        );

        return search(query);
    };

    let channel_id = current_channel_id().await?;

    let existing = Wishlist::query()
        .filter(Wishlist::channel_id.eq(channel_id))
        .filter(Wishlist::product_id.eq(product.id))
        .filter(Wishlist::customer_id.eq(customer.id))
        .first()
        .await?;

    if existing.is_none() {
        WishlistItemCreating { product_id: product.id }.dispatch().await?;

        let item = create!(Wishlist {
            channel_id: channel_id,
            product_id: product.id,
            customer_id: customer.id,
        })
        .await?;

        WishlistItemCreated { item }.dispatch().await?;

        session.flash("success", trans("shop::app.customers.account.wishlist.success", &[]));
    }

    routes::redirect("shop.customers.account.wishlist.index")
}

/// `trim((string) request('query'))`.
fn query() -> String {
    display(&input()["query"]).trim().to_owned()
}

/// `redirect()->route('shop.search.index', ['query' => $query])`.
fn search(query: String) -> laravel::Result<Redirect> {
    Ok(Redirect::to(routes::url(
        "shop.search.index",
        vec![Param::Named("query".into(), query)],
    )?))
}

async fn current_channel_id() -> laravel::Result<u32> {
    Ok(core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .unwrap_or_default())
}

/// `resolveProduct()`: the product whose URL key is the query or its slug, when it is on the
/// current channel, else the first visible, enabled product the storefront search finds for it.
async fn resolve_product(query: &str) -> laravel::Result<Option<Product>> {
    let product = match repository::find_by_slug(query).await? {
        Some(product) => Some(product),
        None => repository::find_by_slug(&query.ascii().slug()).await?,
    };

    if let Some(product) = product
        && product.is_available_in_channel(None).await?
    {
        return Ok(Some(product));
    }

    let params = Map::from_iter([
        ("query".to_owned(), json!(query)),
        ("channel_id".to_owned(), json!(current_channel_id().await?)),
        ("status".to_owned(), json!(1)),
        ("visible_individually".to_owned(), json!(1)),
        ("limit".to_owned(), json!(1)),
    ]);

    Ok(listing::get_all(params).await?.products.into_iter().next())
}
