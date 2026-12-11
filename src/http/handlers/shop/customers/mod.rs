//! The customer pages, `Webkul\Shop\Http\Controllers\Customer`.

pub mod account;
pub mod addresses;
pub mod downloadable_products;
pub mod eu_withdrawals;
pub mod gdpr;
pub mod orders;
pub mod passwords;
pub mod registrations;
pub mod rma;
pub mod sessions;
pub mod wishlist;

use laravel::prelude::*;

use crate::http::auth::customer as auth;
use crate::models::customer::Customer;

/// `auth()->guard('customer')->user()` behind the `customer` middleware, which turns guests away.
pub async fn signed_in_customer(session: &Session) -> laravel::Result<Customer> {
    auth::user(session).await?.ok_or_else(|| laravel::abort(401))
}
