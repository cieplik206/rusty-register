//! Port of `Webkul\Admin\Http\Controllers\Sales\InvoiceController`.

use laravel::db::{self, Values, col};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use md5::{Digest, Md5};
use serde_json::{Value, json};

use crate::admin::data_grids::sales::invoices::OrderInvoiceDataGrid;
use crate::events::InvoiceDuplicateEmailRequested;
use crate::http::handlers::admin::catalog::{request_all, request_boolean};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::{IsArray, Numeric};
use crate::models::sales::{Invoice, Order, OrderItem, OrderPayment};
use crate::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// `admin.sales.invoices.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(OrderInvoiceDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.invoices.index", json!({})).into_response())
}

/// `admin.sales.invoices.view`.
pub async fn show(Params(id): Params<u32>) -> laravel::Result<Response> {
    let invoice = Invoice::find_or_fail(id).await?;

    super::view_data::load_countries().await?;

    Ok(crate::admin_ui::page(
        "admin.sales.invoices.view",
        json!({ "invoice": super::view_data::invoice_data(&invoice).await? }),
    )
    .into_response())
}

/// `admin.sales.invoices.print`: the invoice as a PDF, `invoice-{d-m-Y}.pdf`.
pub async fn print_invoice(Params(id): Params<u32>) -> laravel::Result<Response> {
    let invoice = Invoice::find_or_fail(id).await?;

    invoices::download_pdf(&invoice).await
}

/// The store request: `invoice.items`, the quantity to invoice of each order item.
#[laravel::input]
pub struct StoreInvoice {}

impl ValidatesRequest for StoreInvoice {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .field("invoice.items", [Rule::required(), Rule::custom(IsArray)])
            .keyed("invoice.items")
            .each_value(
                "invoice.items",
                [Rule::required(), Rule::custom(Numeric), Rule::min_value(0)],
            ))
    }
}

/// `admin.sales.invoices.store`: invoices the quantities asked for, recording a payment
/// transaction with it when the admin asks for one.
pub async fn store(session: Session, Params(order_id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    let order = Order::find_or_fail(order_id).await?;

    if !order.can_invoice().await? {
        session.flash("error", trans("admin::app.sales.invoices.create.creation-error", &[]));

        return Ok(Redirect::back());
    }

    request.validate::<StoreInvoice>().await?;

    let input = request_all();
    let items: Vec<(String, Value)> = match &input["invoice"]["items"] {
        Value::Object(items) => items.iter().map(|(id, qty)| (id.clone(), qty.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(id, qty)| (id.to_string(), qty.clone()))
            .collect(),
        _ => Vec::new(),
    };

    if !owns_items(&order, &items).await? || !have_product_to_invoice(&items) {
        session.flash("error", trans("admin::app.sales.invoices.create.product-error", &[]));

        return Ok(Redirect::back());
    }

    if !is_valid_quantity(&items).await? {
        session.flash("error", trans("admin::app.sales.invoices.create.invalid-qty", &[]));

        return Ok(Redirect::back());
    }

    let data = NewInvoice {
        order_id,
        invoice: NewInvoiceItems {
            items: items
                .iter()
                .map(|(id, qty)| (id.parse().unwrap_or_default(), php_int(qty)))
                .collect(),
        },
    };

    let can_create_transaction = request_boolean("can_create_transaction");

    db::transaction(async |_| {
        let invoice = invoices::create(data.clone(), None, None).await?;

        if can_create_transaction {
            create_for_invoice(&invoice, &order).await?;
        }

        Ok(())
    })
    .await?;

    session.flash("success", trans("admin::app.sales.invoices.create.create-success", &[]));

    Ok(Redirect::to(routes::url(
        "admin.sales.orders.view",
        vec![order_id.into()],
    )?))
}

/// `(int) $qty`.
fn php_int(qty: &Value) -> i32 {
    match qty {
        Value::Number(number) => number.as_f64().unwrap_or_default() as i32,
        Value::String(text) => text.trim().parse::<f64>().map_or(0, |qty| qty as i32),
        Value::Bool(flag) => i32::from(*flag),
        _ => 0,
    }
}

/// `$order->ownsItems($itemIds)`: every id is one of the order's top-level items.
async fn owns_items(order: &Order, items: &[(String, Value)]) -> laravel::Result<bool> {
    let owned: Vec<u32> = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .filter(OrderItem::parent_id.is_null())
        .pluck(OrderItem::id)
        .await?;

    Ok(items
        .iter()
        .all(|(id, _)| owned.contains(&id.parse::<u32>().unwrap_or_default())))
}

/// `InvoiceRepository::haveProductToInvoice($data)`: a quantity other than zero.
fn have_product_to_invoice(items: &[(String, Value)]) -> bool {
    items.iter().any(|(_, qty)| php_int(qty) != 0)
}

/// `InvoiceRepository::isValidQuantity($data)`: no quantity beyond what is left to invoice.
async fn is_valid_quantity(items: &[(String, Value)]) -> laravel::Result<bool> {
    for (id, qty) in items {
        let item = OrderItem::find_or_fail(id.parse::<u32>().unwrap_or_default()).await?;
        let qty = qty
            .as_f64()
            .or_else(|| display(qty).trim().parse().ok())
            .unwrap_or_default();

        if qty > f64::from(item.qty_to_invoice()) {
            return Ok(false);
        }
    }

    Ok(true)
}

/// `OrderTransactionRepository::createForInvoice($invoice)`: a transaction of the invoice's total
/// by the order's payment method.
async fn create_for_invoice(invoice: &Invoice, order: &Order) -> laravel::Result<()> {
    let method = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(Some(order.id)))
        .first()
        .await?
        .map(|payment| payment.method);

    db::table("order_transactions")
        .insert(vec![
            Values::new()
                .set("transaction_id", hex::encode(Md5::digest(crate::payment::uniqid(""))))
                .set("status", invoice.state.clone())
                .set("type", method.clone())
                .set("payment_method", method)
                .set("order_id", order.id)
                .set("invoice_id", invoice.id)
                .set("amount", invoice.grand_total.clone())
                .set("created_at", laravel::now().timestamp())
                .set("updated_at", laravel::now().timestamp()),
        ])
        .await?;

    Ok(())
}

#[laravel::input]
#[validate(anyone)]
pub struct DuplicateEmail {
    #[validate(required, email)]
    email: String,
}

/// `admin.sales.invoices.send_duplicate_email`: asks for a copy of the invoice mailed to the
/// address given.
pub async fn send_duplicate_email(
    session: Session,
    Params(id): Params<u32>,
    Valid(form): Valid<DuplicateEmail>,
) -> laravel::Result<Redirect> {
    let invoice = Invoice::find_or_fail(id).await?;
    let invoice_id = invoice.id;

    InvoiceDuplicateEmailRequested {
        invoice,
        duplicate_invoice_email: form.email,
    }
    .dispatch()
    .await?;

    session.flash("success", trans("admin::app.sales.invoices.view.invoice-sent", &[]));

    Ok(Redirect::to(routes::url(
        "admin.sales.invoices.view",
        vec![invoice_id.into()],
    )?))
}

#[laravel::input]
#[validate(anyone)]
pub struct MassUpdateState {
    #[validate(required)]
    indices: Vec<u32>,
    #[validate(required, one_of(["pending", "paid", "overdue"]))]
    value: String,
}

/// `admin.sales.invoices.mass_update.state`: the state of every invoice named.
pub async fn mass_update_state(Valid(form): Valid<MassUpdateState>) -> laravel::Result<Json<Value>> {
    for id in form.indices {
        db::table("invoices")
            .filter(col("id").eq(id))
            .update(
                Values::new()
                    .set("state", form.value.as_str())
                    .set("updated_at", laravel::now().timestamp()),
            )
            .await?;
    }

    Ok(Json(json!({
        "message": trans("admin::app.sales.invoices.index.datagrid.mass-update-success", &[]),
    })))
}
