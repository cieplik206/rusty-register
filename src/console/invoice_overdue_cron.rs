//! Port of `packages/Webkul/Core/src/Console/Commands/InvoiceOverdueCron.php`.

use laravel::console::command;

use crate::sales::invoice_reminders::{in_overdue_and_reminders_limit, send_invoice_reminder};

/// Invoice overdue reminders
#[command("invoice:cron")]
async fn invoice_overdue_cron() -> laravel::Result<()> {
    for invoice in in_overdue_and_reminders_limit().await?.get().await? {
        send_invoice_reminder(invoice).await?;
    }

    Ok(())
}
