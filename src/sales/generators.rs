//! Port of `packages/Webkul/Sales/src/Generators`.
//!
//! `resolveGeneratorClass` hands off to the configured generator class when it implements
//! `Sequencer`; Rust cannot resolve a class by name, so the number always comes from
//! `Sequencer::generate`.

use laravel::db;

use crate::models::sales::{Invoice, Order};
use crate::support::core;

/// Port of `Webkul\Sales\Generators\OrderSequencer::resolveGeneratorClass`: the next order number,
/// from the configured generator or else from the configured prefix, length and suffix around the
/// id after the last order's.
///
/// With `order_number_start` set, numbers come from their own sequence instead, which starts at that
/// number and passes over the ones imported orders already hold.
pub async fn order_sequencer() -> laravel::Result<String> {
    const SETTINGS: &str = "sales.order_settings.order_number.order_number";

    let core = core::load().await?;
    let start = core.config_str(&format!("{SETTINGS}_start")).trim().parse::<i64>();
    if let Some(start) = start.ok().filter(|start| *start > 0) {
        loop {
            let next = db::query!("SELECT rr_next_order_number({start})")
                .scalar::<i64>()
                .await?
                .ok_or_else(|| laravel::Error::msg("The order number sequence gave no number."))?;
            let number = format_number(SETTINGS, next).await?;
            if !Order::query().filter(Order::increment_id.eq(&number)).exists().await? {
                return Ok(number);
            }
        }
    }

    let last_id = Order::query()
        .order_by(Order::id.desc())
        .first()
        .await?
        .map_or(0, |order| order.id);

    format_number(SETTINGS, i64::from(last_id) + 1).await
}

/// Port of `Webkul\Sales\Generators\InvoiceSequencer::resolveGeneratorClass`: the next invoice
/// number, from the configured prefix, length and suffix around the id after the last invoice's.
pub async fn invoice_sequencer() -> laravel::Result<String> {
    let last_id = Invoice::query()
        .order_by(Invoice::id.desc())
        .first()
        .await?
        .map_or(0, |invoice| invoice.id);

    format_number(
        "sales.invoice_settings.invoice_number.invoice_number",
        i64::from(last_id) + 1,
    )
    .await
}

/// Port of `Sequencer::generate`: `$prefix.sprintf("%0{$length}d", $lastId + 1).$suffix`.
async fn format_number(config_prefix: &str, number: i64) -> laravel::Result<String> {
    let core = core::load().await?;

    let prefix = core.config_str(&format!("{config_prefix}_prefix"));
    let length: usize = core
        .config_str(&format!("{config_prefix}_length"))
        .trim()
        .parse()
        .unwrap_or(0);
    let suffix = core.config_str(&format!("{config_prefix}_suffix"));

    Ok(format!("{prefix}{number:0length$}{suffix}"))
}
