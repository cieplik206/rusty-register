//! Port of `packages/Webkul/Omnibus/src/Listeners/ProductPriceChange.php`, subscribed as
//! `Webkul\Omnibus\Providers\EventServiceProvider` lists it.

use laravel::event::{Event, listener};

use super::OmnibusPriceManager;
use crate::events::{ProductCreated, ProductUpdated};

/// `catalog.product.create.after` → `ProductPriceChange::handle`.
#[listener]
pub async fn record_price_on_product_created(event: Event<ProductCreated>) -> laravel::Result<()> {
    OmnibusPriceManager.record_price(&event.product, None).await?;

    Ok(())
}

/// `catalog.product.update.after` → `ProductPriceChange::handle`.
#[listener]
pub async fn record_price_on_product_updated(event: Event<ProductUpdated>) -> laravel::Result<()> {
    OmnibusPriceManager.record_price(&event.product, None).await?;

    Ok(())
}
