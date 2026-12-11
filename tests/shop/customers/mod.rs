//! Port of `packages/Webkul/Shop/tests/Feature/Customers`.

use app::models::core::Channel;
use app::support::core;

mod account;
mod account_overview;
mod channel_isolation;
mod customer_address_state;
mod downloadable_products;
mod forgot_password;
mod gdpr_availability;
mod login_throttle;
mod orders;
mod password_reset_channel;
mod rma_attachment;
mod rma_image_upload;
mod rma_return_period;
mod rma_status;
mod social_login;
mod wishlist;

/// `core()->getCurrentChannel()`.
pub async fn current_channel() -> laravel::Result<Channel> {
    core::load()
        .await?
        .current_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}
