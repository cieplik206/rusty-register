//! Port of `packages/Webkul/Sales/src/Generators`.
//!
//! `resolveGeneratorClass` hands off to the configured generator class when it implements
//! `Sequencer`; Rust cannot resolve a class by name, so the number always comes from
//! `Sequencer::generate`.

use crate::models::sales::{Invoice, Order};
use crate::support::core;

/// Port of `Webkul\Sales\Generators\OrderSequencer::resolveGeneratorClass`: the next order number,
/// from the configured generator or else from the configured prefix, length and suffix around the
/// id after the last order's.
pub async fn order_sequencer() -> laravel::Result<String> {
    let last_id = Order::query()
        .order_by(Order::id.desc())
        .first()
        .await?
        .map_or(0, |order| order.id);

    generate("sales.order_settings.order_number.order_number", last_id).await
}

/// Port of `Webkul\Sales\Generators\InvoiceSequencer::resolveGeneratorClass`: the next invoice
/// number, from the configured prefix, length and suffix around the id after the last invoice's.
pub async fn invoice_sequencer() -> laravel::Result<String> {
    let last_id = Invoice::query()
        .order_by(Invoice::id.desc())
        .first()
        .await?
        .map_or(0, |invoice| invoice.id);

    generate("sales.invoice_settings.invoice_number.invoice_number", last_id).await
}

/// Port of `Sequencer::generate`: `$prefix.sprintf("%0{$length}d", $lastId + 1).$suffix`.
async fn generate(config_prefix: &str, last_id: u32) -> laravel::Result<String> {
    let core = core::load().await?;

    let prefix = core.config_str(&format!("{config_prefix}_prefix"));
    let length: usize = core
        .config_str(&format!("{config_prefix}_length"))
        .trim()
        .parse()
        .unwrap_or(0);
    let suffix = core.config_str(&format!("{config_prefix}_suffix"));

    Ok(format!("{prefix}{:0length$}{suffix}", u64::from(last_id) + 1))
}
