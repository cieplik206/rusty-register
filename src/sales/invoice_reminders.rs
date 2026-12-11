//! Port of `packages/Webkul/Sales/src/Traits/InvoiceReminder.php`.

use laravel::db::Builder;
use laravel::mail;
use laravel::model::update;
use laravel::time::Span;

use crate::models::sales::Invoice;
use crate::shop::mail::customer::InvoiceOverdueReminder;
use crate::support::core;
use crate::support::php;

/// `getOverdueRemindersLimit()`: `0` for no limit.
async fn overdue_reminders_limit() -> laravel::Result<i64> {
    let limit = core::load()
        .await?
        .config_str("sales.invoice_settings.invoice_reminders.reminders_limit");

    Ok(php_int(&limit))
}

/// `getIntervalBetweenReminders()`: an ISO 8601 duration, a day unless configured.
async fn interval_between_reminders() -> laravel::Result<String> {
    let interval = core::load()
        .await?
        .config_str("sales.invoice_settings.invoice_reminders.interval_between_reminders");

    Ok(if interval.is_empty() || interval == "0" {
        "P1D".to_owned()
    } else {
        interval
    })
}

/// Port of `InvoiceReminder::scopeInOverdueAndRemindersLimit`: the overdue invoices whose next
/// reminder is due and that have not had every reminder the configured limit allows.
pub async fn in_overdue_and_reminders_limit() -> laravel::Result<Builder<Invoice>> {
    let mut query = Invoice::query()
        .filter(Invoice::state.eq(Invoice::STATUS_OVERDUE))
        .filter(Invoice::next_reminder_at.le(laravel::now()) | Invoice::next_reminder_at.is_null());

    let limit = overdue_reminders_limit().await?;

    if limit != 0 {
        query = query.filter(Invoice::reminders.lt(i32::try_from(limit).unwrap_or(i32::MAX)));
    }

    Ok(query)
}

/// Port of `InvoiceReminder::sendInvoiceReminder`: queues the overdue reminder to the customer
/// who placed the order, counts it, and schedules the next one at midnight after the configured
/// interval.
pub async fn send_invoice_reminder(mut invoice: Invoice) -> laravel::Result<()> {
    let limit = overdue_reminders_limit().await?;

    if limit != 0 && i64::from(invoice.reminders) >= limit {
        return Ok(());
    }

    let interval: Span = interval_between_reminders()
        .await?
        .parse()
        .map_err(|error| laravel::Error::msg(format!("Invalid reminder interval: {error}")))?;

    invoice.load(Invoice::order).await?;

    mail::queue(InvoiceOverdueReminder {
        invoice: invoice.clone(),
    })
    .await?;

    let next_reminder_at = php::now().checked_add(interval)?.start_of_day()?.timestamp();

    update!(invoice {
        reminders += 1,
        next_reminder_at: next_reminder_at,
    })
    .await?;

    Ok(())
}

/// `(int) $value` of a configured string.
fn php_int(value: &str) -> i64 {
    let value = value.trim_start();
    let digits: String = value
        .char_indices()
        .take_while(|&(index, character)| character.is_ascii_digit() || (index == 0 && matches!(character, '-' | '+')))
        .map(|(_, character)| character)
        .collect();

    digits.parse().unwrap_or(0)
}
