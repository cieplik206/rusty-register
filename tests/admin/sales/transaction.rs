//! Port of `packages/Webkul/Admin/tests/Feature/Sales/TransactionTest.php`.

use app::models::sales::{Invoice, Order, OrderTransaction};
use app::support::translator::trans;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use super::get_json;
use crate::support::order::{OrderItemEntry, create_order, invoice_order, ship_order};
use crate::support::product::{create_simple_product, decimal};
use crate::support::{admin_session, assert_see_text, login_as_admin, route, route_with};

/// `orderAwaitingPayment($amount)`: a money transfer order awaiting payment, with an unpaid invoice
/// for the given amount.
async fn order_awaiting_payment(amount: f64) -> laravel::Result<Order> {
    let mut order = create_order(
        json!({
            "status": Order::STATUS_PENDING_PAYMENT,
            "payment_method": "moneytransfer",
        }),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "price": amount }),
        )],
        None,
    )
    .await?;

    invoice_order(
        &order,
        vec![],
        Some(Invoice::STATUS_PENDING),
        Some(Order::STATUS_PENDING_PAYMENT),
    )
    .await?;

    order.refresh().await?;
    order.load(Order::items).await?;

    Ok(order)
}

/// `$order->invoices->first()`.
async fn first_invoice(order: &Order) -> laravel::Result<Invoice> {
    Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await
}

// Index

#[laravel::test(app = crate::support::payments::app)]
async fn should_return_the_transactions_index_page(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let response = app
        .get(route("admin.sales.transactions.index"))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    assert_see_text(&response, &trans("admin::app.sales.transactions.index.title", &[]));
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_deny_guest_access_to_the_transactions_index_page(app: Application) -> laravel::Result<()> {
    app.get(route("admin.sales.transactions.index"))
        .await
        .assert_redirect_to(route("admin.session.create"));
    Ok(())
}

// Store

#[laravel::test(app = crate::support::payments::app)]
async fn should_record_a_full_payment_mark_the_invoice_paid_and_move_the_order_to_processing(
    app: Application,
) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let invoice = first_invoice(&order).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": invoice.id,
            "payment_method": "moneytransfer",
            "amount": 100,
        }))
        .await
        .assert_ok()
        .assert_json_path(
            "message",
            trans("admin::app.sales.transactions.index.create.transaction-saved", &[]),
        );

    app.assert_database_has(
        "order_transactions",
        json!({
            "order_id": order.id,
            "invoice_id": invoice.id,
            "payment_method": "moneytransfer",
            "status": "paid",
        }),
    )
    .await;

    app.assert_database_has(
        "invoices",
        json!({
            "id": invoice.id,
            "state": Invoice::STATUS_PAID,
        }),
    )
    .await;

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_PROCESSING,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_complete_the_order_when_the_invoice_it_pays_was_already_shipped(
    app: Application,
) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    ship_order(&order, vec![], None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": first_invoice(&order).await?.id,
            "payment_method": "moneytransfer",
            "amount": 100,
        }))
        .await
        .assert_ok();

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

#[laravel::test(app = crate::support::payments::app)]
async fn should_leave_the_invoice_unpaid_after_a_partial_payment(app: Application) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let invoice = first_invoice(&order).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": invoice.id,
            "payment_method": "moneytransfer",
            "amount": 40,
        }))
        .await
        .assert_ok();

    app.assert_database_has(
        "order_transactions",
        json!({
            "invoice_id": invoice.id,
            "amount": 40,
        }),
    )
    .await;

    app.assert_database_has(
        "invoices",
        json!({
            "id": invoice.id,
            "state": Invoice::STATUS_PENDING,
        }),
    )
    .await;

    app.assert_database_has(
        "orders",
        json!({
            "id": order.id,
            "status": Order::STATUS_PENDING_PAYMENT,
        }),
    )
    .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_transaction_for_an_invoice_that_does_not_exist(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let last: Option<u32> = Invoice::query().max(Invoice::id).await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": last.unwrap_or(0) + 1,
            "payment_method": "moneytransfer",
            "amount": 10,
        }))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.transactions.index.create.invoice-missing", &[]),
        );
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_transaction_for_an_invoice_that_is_already_paid(app: Application) -> laravel::Result<()> {
    let order = create_order(json!({}), vec![OrderItemEntry::default()], None).await?;

    let invoice = invoice_order(&order, vec![], None, None).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": invoice.id,
            "payment_method": "moneytransfer",
            "amount": 10,
        }))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans("admin::app.sales.transactions.index.create.already-paid", &[]),
        );

    app.assert_database_missing("order_transactions", json!({ "invoice_id": invoice.id }))
        .await;
    Ok(())
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_transaction_that_exceeds_the_invoice_total(app: Application) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": first_invoice(&order).await?.id,
            "payment_method": "moneytransfer",
            "amount": 100.01,
        }))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.transactions.index.create.transaction-amount-exceeds",
                &[],
            ),
        );

    app.assert_database_missing("order_transactions", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

async fn should_refuse_a_transaction_of_a_zero_or_negative_amount(
    app: Application,
    amount: f64,
) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({
            "invoice_id": first_invoice(&order).await?.id,
            "payment_method": "moneytransfer",
            "amount": amount,
        }))
        .await
        .assert_bad_request()
        .assert_json_path(
            "message",
            trans(
                "admin::app.sales.transactions.index.create.transaction-amount-zero",
                &[],
            ),
        );

    app.assert_database_missing("order_transactions", json!({ "order_id": order.id }))
        .await;
    Ok(())
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_transaction_of_a_zero_or_negative_amount__dataset_zero(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_a_transaction_of_a_zero_or_negative_amount(app, 0.0).await
}

#[allow(non_snake_case)]
#[laravel::test(app = crate::support::payments::app)]
async fn should_refuse_a_transaction_of_a_zero_or_negative_amount__dataset_negative(
    app: Application,
) -> laravel::Result<()> {
    should_refuse_a_transaction_of_a_zero_or_negative_amount(app, -10.0).await
}

#[laravel::test(app = crate::support::payments::app)]
async fn should_fail_validation_when_required_fields_are_missing_on_store(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    get_json(app.post(route("admin.sales.transactions.store")))
        .with_session(admin_session(&admin))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["invoice_id"])
        .assert_invalid(&["payment_method"])
        .assert_invalid(&["amount"]);
    Ok(())
}

// View

#[laravel::test(app = crate::support::payments::app)]
async fn should_return_the_transaction_details(app: Application) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let transaction = create!(OrderTransaction::factory() {
        transaction_id: laravel::str::uuid().simple().to_string(),
        r#type: "moneytransfer",
        payment_method: "moneytransfer",
        status: "paid",
        order_id: order.id,
        invoice_id: first_invoice(&order).await?.id,
        amount: decimal(100.0),
    })
    .await?;

    let admin = login_as_admin().await?;

    get_json(app.get(route_with("admin.sales.transactions.view", vec![transaction.id.into()])))
        .with_session(admin_session(&admin))
        .await
        .assert_ok()
        .assert_json_path("data.id", transaction.id)
        .assert_json_path("data.transaction_id", &transaction.transaction_id)
        .assert_json_path("data.order_id", order.id);
    Ok(())
}

#[laravel::test(app = crate::support::payments::app_with_online)]
async fn should_refuse_a_transaction_paid_with_a_method_that_is_not_manual(app: Application) -> laravel::Result<()> {
    let order = order_awaiting_payment(100.0).await?;

    let invoice = first_invoice(&order).await?;

    let admin = login_as_admin().await?;
    let session = admin_session(&admin);

    // The index offers the manual methods only.
    let index = app
        .get(route("admin.sales.transactions.index"))
        .with_session(session.clone())
        .await;
    index.assert_ok();
    let offered = crate::support::page_props(&index)["paymentMethods"].to_string();
    assert!(offered.contains("moneytransfer"), "{offered}");
    assert!(!offered.contains(crate::support::payments::ONLINE), "{offered}");

    for method in [crate::support::payments::ONLINE, "paypal_standard"] {
        let response = get_json(app.post(route("admin.sales.transactions.store")))
            .with_session(session.clone())
            .json(json!({
                "invoice_id": invoice.id,
                "payment_method": method,
                "amount": 100,
            }))
            .await;
        response.assert_status(422);
        assert!(
            response.json()["errors"]["payment_method"].is_array(),
            "{}",
            response.text()
        );
    }

    app.assert_database_missing("order_transactions", json!({ "order_id": order.id }))
        .await;
    Ok(())
}
