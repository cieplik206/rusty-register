//! Port of `packages/Webkul/Admin/tests/Feature/Sales/InvoiceTest.php`.

use std::path::Path;

use app::events::InvoiceDuplicateEmailRequested;
use app::models::sales::{Invoice, Order};
use app::shop::mail::InvoicedNotification;
use app::support::faker::safe_email;
use app::support::php;
use app::support::translator::trans;
use laravel::http::client::Attachment;
use laravel::numeric::Decimal;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::view::{data, view};
use serde_json::{Value, json};

use super::get_json;
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::{create_simple_product, create_virtual_product};
use crate::support::{
    admin_session, assert_price, assert_see_text, fake, form_fields, login_as_admin, login_as_admin_with_permissions,
    route, route_with, set_config,
};

/// `invoiceMarkup($invoice)`: the markup an invoice is printed from, rendered the way the
/// controller renders it.
async fn invoice_markup(invoice: &Invoice) -> laravel::Result<String> {
    let mut invoice = invoice.clone();
    invoice.load(Invoice::order).await?;

    let order_currency_code = invoice
        .order
        .as_ref()
        .and_then(|order| order.order_currency_code.clone());

    Ok(view(
        "shop.customers.account.orders.pdf",
        data! {
            "invoice" => invoice,
            "orderCurrencyCode" => order_currency_code,
        },
    )
    .render()?
    .into_string())
}

/// `[$id => $value]`: a PHP array keyed by an id.
fn keyed(id: u32, value: Value) -> Value {
    json!({ id.to_string(): value })
}

/// `(float) $decimal`.
fn float(value: &Option<Decimal>) -> f64 {
    value
        .as_ref()
        .map(|value| value.to_string().parse().unwrap_or_default())
        .unwrap_or_default()
}

/// PHP's `base64_encode`.
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);

    for chunk in bytes.chunks(3) {
        let triple = (u32::from(chunk[0]) << 16)
            | (u32::from(chunk.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(chunk.get(2).copied().unwrap_or(0));

        encoded.push(ALPHABET[(triple >> 18) as usize & 63] as char);
        encoded.push(ALPHABET[(triple >> 12) as usize & 63] as char);
        encoded.push(if chunk.len() > 1 {
            ALPHABET[(triple >> 6) as usize & 63] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            ALPHABET[triple as usize & 63] as char
        } else {
            '='
        });
    }

    encoded
}

async fn default_order() -> laravel::Result<Order> {
    create_order(json!({}), vec![OrderItemEntry::default()], None).await
}

// Index

#[laravel::test]
async fn should_return_the_invoices_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.invoices.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.invoices.index.title", &[]));
    Ok(())
}

#[laravel::test]
async fn should_deny_guest_access_to_the_invoices_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.invoices.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test]
async fn should_invoice_the_ordered_quantity_record_it_on_the_item_and_move_the_order_to_processing(
    app: Application,
) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2, "price": 100 }),
        )],
        None,
    )
    .await?;

    let item = order.items[0].clone();

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(item.id, json!(2)) },
        }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .assert_session_has("success", trans("admin::app.sales.invoices.create.create-success", &[]));

    let invoice = Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await?;

    assert_eq!(invoice.state.as_deref(), Some(Invoice::STATUS_PAID));
    assert_eq!(invoice.total_qty, Some(2));
    assert_price(200.0, float(&invoice.sub_total), None);
    assert_price(200.0, float(&invoice.grand_total), None);

    app.assert_database_has(
        "invoice_items",
        json!({
            "invoice_id": invoice.id,
            "order_item_id": item.id,
            "qty": 2,
        }),
    )
    .await;

    app.assert_database_has(
        "order_items",
        json!({
            "id": item.id,
            "qty_invoiced": 2,
        }),
    )
    .await;

    order.refresh().await?;

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PROCESSING));
    assert_price(200.0, float(&order.grand_total_invoiced), None);
    assert_price(0.0, float(&Some(order.total_due().await?)), None);
    Ok(())
}

#[laravel::test]
async fn should_record_a_payment_transaction_when_the_admin_asks_for_one_with_the_invoice(
    app: Application,
) -> laravel::Result<()> {
    let order = create_order(
        json!({ "payment_method": "cashondelivery" }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
            "can_create_transaction": "1",
        }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    let invoice_id = Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .first()
        .await?
        .map(|invoice| invoice.id);

    app.assert_database_has(
        "order_transactions",
        json!({
            "order_id": order.id,
            "invoice_id": invoice_id,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_record_no_payment_transaction_when_the_admin_does_not_ask_for_one(
    app: Application,
) -> laravel::Result<()> {
    let order = create_order(
        json!({ "payment_method": "cashondelivery" }),
        vec![OrderItemEntry::default()],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
        }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_missing("order_transactions", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_complete_an_order_of_non_stockable_items_as_soon_as_it_is_invoiced(
    app: Application,
) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_virtual_product(json!({})).await?),
            json!({ "qty_ordered": 1 }),
        )],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
        }))
        .await
        .assert_redirect_to(route_with("admin.sales.orders.view", vec![order.id.into()]));

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_COMPLETED,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_accumulate_partial_invoices_on_the_order_item(app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 3 }),
        )],
        None,
    )
    .await?;

    let item = order.items[0].clone();

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(item.id, json!(1)) },
        }))
        .await
        .assert_redirect();

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(item.id, json!(2)) },
        }))
        .await
        .assert_redirect();

    assert_eq!(
        Invoice::query()
            .filter(Invoice::order_id.eq(Some(order.id)))
            .count()
            .await?,
        2
    );

    app.assert_database_has(
        "order_items",
        json!({
            "id": item.id,
            "qty_invoiced": 3,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_invoice_for_more_than_the_quantity_left_to_invoice(app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.invoices.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(3)) },
        })))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.invoices.create.invalid-qty", &[]));

    app.assert_database_missing("invoices", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_an_invoice_with_no_quantity_at_all(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.invoices.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(0)) },
        })))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.invoices.create.product-error", &[]));

    app.assert_database_missing("invoices", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[laravel::test]
async fn should_refuse_to_invoice_an_order_with_nothing_left_to_invoice(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    app.post(route_with("admin.sales.invoices.store", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .form(form_fields(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
        })))
        .await
        .assert_redirect()
        .assert_session_has("error", trans("admin::app.sales.invoices.create.creation-error", &[]));

    assert_eq!(
        Invoice::query()
            .filter(Invoice::order_id.eq(Some(order.id)))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test]
async fn should_store_an_invoice_and_send_email_notification(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_invoice",
        json!(1),
    )])
    .await?;

    let order = default_order().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
        }))
        .await
        .assert_redirect();

    app.assert_database_has("invoices", json!({ "order_id": order.id }))
        .await;

    let email = order.customer_email.clone().unwrap_or_default();
    mail.assert_queued_where::<InvoicedNotification>(|queued| queued.has_to(&email));
    Ok(())
}

#[laravel::test]
async fn should_mark_only_the_invoice_it_mails_as_emailed_leaving_every_other_invoice_as_it_was(
    app: Application,
) -> laravel::Result<()> {
    let _mail = laravel::mail::fake();

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_invoice",
        json!(0),
    )])
    .await?;

    let earlier = invoice_order(&default_order().await?, vec![], None, None).await?;

    set_config(&[(
        "emails.general.notifications.emails.general.notifications.new_invoice",
        json!(1),
    )])
    .await?;

    let order = default_order().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(order.items[0].id, json!(1)) },
        }))
        .await
        .assert_redirect();

    let invoice = Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await?;

    assert!(invoice.email_sent);
    assert!(
        !earlier
            .fresh()
            .await?
            .expect("the earlier record still exists")
            .email_sent
    );
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_invoice_items_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["invoice.items"]);
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_invoice_item_quantity_is_not_numeric(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let admin = login_as_admin().await?;

    let item_id = order.items[0].id;

    get_json(app.post(route_with("admin.sales.invoices.store", vec![order.id.into()])))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice": { "items": keyed(item_id, json!("invalid")) },
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[&format!("invoice.items.{item_id}")]);
    Ok(())
}

// View

#[laravel::test]
async fn should_return_the_invoice_view_page(app: Application) -> laravel::Result<()> {
    let order = default_order().await?;

    let invoice = invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.invoices.view", vec![invoice.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(
        &response,
        &trans(
            "admin::app.sales.invoices.view.title",
            &[("invoice_id", invoice.increment_id.as_deref().unwrap_or_default())],
        ),
    );
    assert_see_text(&response, order.customer_email.as_deref().unwrap_or_default());
    Ok(())
}

// Print

#[laravel::test]
async fn should_download_the_invoice_as_a_pdf(app: Application) -> laravel::Result<()> {
    let invoice = invoice_order(&default_order().await?, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let created_at = invoice
        .created_at
        .expect("the invoice has a creation time")
        .in_tz(&php::timezone())?
        .strftime("%d-%m-%Y")
        .to_string();

    app.get(route_with("admin.sales.invoices.print", vec![invoice.id.into()]))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_download(&format!("invoice-{created_at}.pdf"));
    Ok(())
}

#[laravel::test]
async fn should_show_the_saved_logo_on_the_invoice_whatever_size_it_was_saved_at(
    _app: Application,
) -> laravel::Result<()> {
    let logo = Attachment::fake_image("logo.png", 3000, 2000)
        .read(Path::new("."))
        .await
        .expect("the fake image reads");

    storage::disk(&laravel::config().filesystems.default)?
        .put("configurations/logo.png", logo.clone())
        .await?;

    set_config(&[(
        "sales.invoice_settings.pdf_print_outs.logo",
        json!("configurations/logo.png"),
    )])
    .await?;

    let markup = invoice_markup(&invoice_order(&default_order().await?, vec![], None, None).await?).await?;

    assert!(markup.contains(&base64_encode(&logo)));
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_default_logo_when_the_store_has_saved_none(_app: Application) -> laravel::Result<()> {
    let markup = invoice_markup(&invoice_order(&default_order().await?, vec![], None, None).await?).await?;

    assert!(markup.contains("data:image/png;base64,iVBORw0KGgo"));
    Ok(())
}

#[laravel::test]
async fn should_fall_back_to_the_default_logo_when_the_saved_one_is_no_longer_on_disk(
    _app: Application,
) -> laravel::Result<()> {
    set_config(&[(
        "sales.invoice_settings.pdf_print_outs.logo",
        json!("configurations/deleted.png"),
    )])
    .await?;

    let markup = invoice_markup(&invoice_order(&default_order().await?, vec![], None, None).await?).await?;

    assert!(markup.contains("data:image/png;base64,iVBORw0KGgo"));
    Ok(())
}

// Duplicate Email

#[laravel::test]
async fn should_send_a_duplicate_invoice_to_the_given_email_address(app: Application) -> laravel::Result<()> {
    let events = laravel::event::fake();

    let invoice = invoice_order(&default_order().await?, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    let email = fake(safe_email);

    app.post(route_with(
        "admin.sales.invoices.send_duplicate_email",
        vec![invoice.id.into()],
    ))
    .with_session(admin_session(&admin))
    .form(form_fields(json!({ "email": email })))
    .await
    .assert_redirect_to(route_with("admin.sales.invoices.view", vec![invoice.id.into()]))
    .assert_session_has("success", trans("admin::app.sales.invoices.view.invoice-sent", &[]));

    events.assert_dispatched_where::<InvoiceDuplicateEmailRequested>(|event| {
        event.invoice.id == invoice.id && event.duplicate_invoice_email == email
    });
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_the_duplicate_invoice_email_is_invalid(app: Application) -> laravel::Result<()> {
    let invoice = invoice_order(&default_order().await?, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route_with(
        "admin.sales.invoices.send_duplicate_email",
        vec![invoice.id.into()],
    )))
    .with_session(admin_session(&admin))
    .json(json!({ "email": "not-an-email" }))
    .await
    .assert_unprocessable()
    .assert_invalid(&["email"]);
    Ok(())
}

// Mass Update

#[laravel::test]
async fn should_deny_a_low_privilege_admin_from_mass_updating_invoice_state(app: Application) -> laravel::Result<()> {
    let invoice = invoice_order(&default_order().await?, vec![], Some(Invoice::STATUS_PENDING), None).await?;

    let admin = login_as_admin_with_permissions(&["dashboard"]).await?;

    get_json(app.post(route("admin.sales.invoices.mass_update.state")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": [invoice.id],
            "value": Invoice::STATUS_PAID,
        }))
        .await
        .assert_unauthorized();

    app.assert_database_has(
        "invoices",
        json!({
            "id": invoice.id,
            "state": Invoice::STATUS_PENDING,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_allow_an_authorized_admin_to_mass_update_invoice_state(app: Application) -> laravel::Result<()> {
    let invoice = invoice_order(&default_order().await?, vec![], Some(Invoice::STATUS_PENDING), None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.invoices.mass_update.state")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": [invoice.id],
            "value": Invoice::STATUS_PAID,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.sales.invoices.index.datagrid.mass-update-success", &[]),
        );

    app.assert_database_has(
        "invoices",
        json!({
            "id": invoice.id,
            "state": Invoice::STATUS_PAID,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn should_fail_validation_when_mass_updating_invoice_state_to_an_invalid_value(
    app: Application,
) -> laravel::Result<()> {
    let invoice = invoice_order(&default_order().await?, vec![], Some(Invoice::STATUS_PENDING), None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.invoices.mass_update.state")))
        .with_session(admin_session(&admin))
        .json(json!({
            "indices": [invoice.id],
            "value": "hacked",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["value"]);

    app.assert_database_has(
        "invoices",
        json!({
            "id": invoice.id,
            "state": Invoice::STATUS_PENDING,
        }),
    )
    .await;
    Ok(())
}
