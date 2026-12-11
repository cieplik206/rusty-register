//! Port of `packages/Webkul/Sales/tests/Unit/InvoiceReminderTest.php`.

use app::models::sales::Invoice;
use app::shop::mail::customer::InvoiceOverdueReminder;
use app::support::core;
use laravel::mail;
use laravel::testing::prelude::*;

use crate::support::order::{OrderItemEntry, create_order, invoice_order};

// Overdue Reminders

#[laravel::test]
async fn should_send_the_overdue_reminder_to_the_customer_who_placed_the_order(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    let mut invoice = invoice_order(&order, vec![], Some(Invoice::STATUS_OVERDUE), None).await?;

    app.command("invoice:cron").await.assert_successful();

    let customer_email = order.customer_email.clone().unwrap_or_default();
    mail.assert_queued_where::<InvoiceOverdueReminder>(|queued| {
        queued.mailable().invoice.id == invoice.id && queued.has_to(&customer_email)
    });

    invoice.refresh().await?;
    assert_eq!(invoice.reminders, 1);
    Ok(())
}

#[laravel::test]
async fn should_not_send_the_overdue_reminder_to_the_store_sender_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let invoice = invoice_order(
        &create_order(json!({}), vec![OrderItemEntry::default()], None).await?,
        vec![],
        Some(Invoice::STATUS_OVERDUE),
        None,
    )
    .await?;

    app.command("invoice:cron").await.assert_successful();

    let sender_email = core::load().await?.sender_email_details().email;
    let sent_to_sender = mail
        .queued::<InvoiceOverdueReminder>()
        .iter()
        .any(|queued| queued.mailable().invoice.id == invoice.id && queued.has_to(&sender_email));

    assert!(
        !sent_to_sender,
        "The overdue reminder of invoice [{}] was queued to the store sender address.",
        invoice.id
    );
    Ok(())
}
