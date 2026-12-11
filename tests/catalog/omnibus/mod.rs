//! Port of `packages/Webkul/Omnibus/tests`, with the `OmnibusEnablement` concern of its test case.

use app::models::core::Channel;
use app::models::omnibus::OmnibusPrice;
use app::support::core;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::time::Timestamp;

use crate::support::product::decimal;

mod console_commands;
mod descendant_resolution;
mod enablement;
mod lowest_price;
mod price_recording;
mod storefront;

/// `setOmnibusEnabled($enabled)`: an explicit `1` or `0` in the current channel's
/// `catalog.products.omnibus.is_enabled` row, the row the admin settings page writes, with the
/// cached settings forgotten.
async fn set_omnibus_enabled(enabled: bool) -> laravel::Result<()> {
    let channel_code = current_channel().await?.code;

    db::table("core_config")
        .filter(db::col("code").eq("catalog.products.omnibus.is_enabled"))
        .filter(db::col("channel_code").eq(channel_code.as_str()))
        .delete()
        .await?;

    let now = laravel::now().timestamp();
    db::table("core_config")
        .insert(values! {
            code: "catalog.products.omnibus.is_enabled",
            value: if enabled { "1" } else { "0" },
            channel_code: channel_code.as_str(),
            created_at: now,
            updated_at: now,
        })
        .await?;

    core::refresh().await?;

    Ok(())
}

/// `core()->getCurrentChannel()`.
async fn current_channel() -> laravel::Result<Channel> {
    core::load()
        .await?
        .current_channel()
        .cloned()
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `core()->getCurrentCurrencyCode()`.
async fn current_currency_code() -> laravel::Result<String> {
    core::load()
        .await?
        .current_currency()
        .map(|currency| currency.code.clone())
        .ok_or_else(|| laravel::Error::msg("There is no current currency."))
}

/// `OmnibusPrice::query()->create([...])` in the current channel and currency.
async fn create_snapshot(product_id: u32, price: f64, recorded_at: Timestamp) -> laravel::Result<OmnibusPrice> {
    create!(OmnibusPrice {
        product_id: product_id,
        channel_id: current_channel().await?.id,
        currency_code: current_currency_code().await?,
        price: decimal(price),
        recorded_at: recorded_at,
    })
    .await
}
