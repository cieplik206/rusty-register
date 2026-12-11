//! Port of `packages/Webkul/Sales/tests/Unit/InvoiceSaveableTest.php`.

use app::models::sales::Invoice;
use app::sales::invoices;
use laravel::db;
use laravel::model::Model;
use laravel::testing::prelude::*;

use crate::support::order::{OrderItemEntry, create_order, invoice_order};

// An Invoice Stays Saveable After Creation

#[laravel::test]
async fn should_leave_no_attribute_on_the_invoice_that_its_table_has_no_column_for(
    _app: Application,
) -> laravel::Result<()> {
    invoice_order(
        &create_order(json!({}), vec![OrderItemEntry::default()], None).await?,
        vec![],
        None,
        None,
    )
    .await?;

    // `$invoice->getAttributes()`: a Rust model carries exactly the columns of its struct.
    let columns: Vec<String> = db::default_connection()?
        .schema()
        .columns(Invoice::META.table)
        .await?
        .into_iter()
        .map(|column| column.name)
        .collect();

    let missing: Vec<&str> = Invoice::META
        .columns
        .iter()
        .map(|field| field.name)
        .filter(|name| !columns.iter().any(|column| column == name))
        .collect();

    assert_eq!(missing, Vec::<&str>::new());
    Ok(())
}

#[laravel::test]
async fn should_still_save_an_invoice_the_repository_has_just_created(_app: Application) -> laravel::Result<()> {
    let mut invoice = invoice_order(
        &create_order(json!({}), vec![OrderItemEntry::default()], None).await?,
        vec![],
        None,
        None,
    )
    .await?;

    invoices::update_state(&invoice, "paid").await?;

    invoice.refresh().await?;
    assert_eq!(invoice.state.as_deref(), Some("paid"));
    Ok(())
}
