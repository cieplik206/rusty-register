//! `Webkul\Shop\Http\Controllers\Customer\Account\WishlistController`: the wishlist page, which
//! loads its items from the wishlist API.

use crate::support::views::composed as view;
use laravel::prelude::*;

use crate::support::core::{self, config::is_truthy};

/// `shop.customers.account.wishlist.index`.
pub async fn index() -> laravel::Result<Response> {
    let core = core::load().await?;

    if !is_truthy(&core.config_data("customer.settings.wishlist.wishlist_option")) {
        return Err(laravel::abort(404));
    }

    Ok(view("shop.customers.account.wishlist.index", ()).into_response())
}
