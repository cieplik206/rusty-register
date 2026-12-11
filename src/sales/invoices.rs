//! Port of `packages/Webkul/Sales/src/Repositories/InvoiceRepository.php` and
//! `InvoiceItemRepository.php`, and the invoice printed as a PDF.

use crate::support::views::composed as view;
use laravel::db;
use laravel::http::Response;
use laravel::model::{create, update};
use laravel::view::data;
use serde_json::Value;

use super::{
    channel_inventories, children_of, divide, downloadable_link_purchased, generators, is_composite, manages_stock,
    order_items, orders, product_of, shows_quantity_box, whole,
};
use crate::checkout::{decimal, float, float_or_zero};
use crate::events::{InvoiceSaved, InvoiceSaving, ProductUpdated};
use crate::models::product::{Product, ProductOrderedInventory};
use crate::models::sales::{Invoice, InvoiceItem, Order, OrderItem};
use crate::support::core::pdf_handler;
use crate::support::php;
use crate::support::views::countries::share_countries;
use crate::support::views::order_data::invoice_data;

/// The `$data` an invoice is created from: the order, and the quantity to invoice of each order
/// item (`['order_id' => .., 'invoice' => ['items' => [$orderItemId => $qty]]]`).
#[derive(Clone, Debug)]
pub struct NewInvoice {
    pub order_id: u32,
    pub invoice: NewInvoiceItems,
}

/// `$data['invoice']`.
#[derive(Clone, Debug)]
pub struct NewInvoiceItems {
    /// Each order item's id and the quantity of it to invoice, in the order given.
    pub items: Vec<(u32, i32)>,
}

/// Port of `Webkul\Sales\Repositories\InvoiceRepository::create`: invoices the given quantities
/// of the order's items, in `invoice_state` (`paid` when `None`), then moves the order to
/// `order_state` or to the state its invoices and shipments put it in.
///
/// PHP also writes `order_address_id`, a column the `invoices` table does not have.
pub async fn create(
    data: NewInvoice,
    invoice_state: Option<&str>,
    order_state: Option<&str>,
) -> laravel::Result<Invoice> {
    db::transaction(async |_| create_invoice(&data, invoice_state, order_state).await).await
}

async fn create_invoice(
    data: &NewInvoice,
    invoice_state: Option<&str>,
    order_state: Option<&str>,
) -> laravel::Result<Invoice> {
    InvoiceSaving {
        order_id: data.order_id,
    }
    .dispatch()
    .await?;

    let order = Order::find_or_fail(data.order_id).await?;

    let total_qty: i32 = data.invoice.items.iter().map(|(_, qty)| qty).sum();

    let invoice = create!(Invoice {
        increment_id: generators::invoice_sequencer().await?,
        order_id: order.id,
        total_qty: total_qty,
        state: invoice_state.unwrap_or("paid"),
        base_currency_code: order.base_currency_code.clone(),
        channel_currency_code: order.channel_currency_code.clone(),
        order_currency_code: order.order_currency_code.clone(),
    })
    .await?;

    for &(item_id, qty) in &data.invoice.items {
        if qty == 0 {
            continue;
        }

        let mut order_item = OrderItem::find_or_fail(item_id).await?;

        let qty = qty.min(order_item.qty_to_invoice());
        let qty_ordered = f64::from(order_item.qty_ordered.unwrap_or(0));
        let share = |amount: Option<&laravel::numeric::Decimal>| -> laravel::Result<f64> {
            Ok(divide(float_or_zero(amount), qty_ordered)? * f64::from(qty))
        };

        let tax_amount = share(order_item.tax_amount.as_ref())?;
        let base_tax_amount = share(order_item.base_tax_amount.as_ref())?;
        let price = float(&order_item.price);
        let base_price = float(&order_item.base_price);

        let invoice_item = create!(InvoiceItem {
            invoice_id: invoice.id,
            order_item_id: order_item.id,
            name: order_item.name.clone(),
            sku: order_item.sku.clone(),
            qty: qty,
            price: decimal(price),
            price_incl_tax: decimal(price + tax_amount),
            base_price: decimal(base_price),
            base_price_incl_tax: decimal(base_price + base_tax_amount),
            total_incl_tax: decimal(price * f64::from(qty) + tax_amount),
            total: decimal(price * f64::from(qty)),
            base_total: decimal(base_price * f64::from(qty)),
            base_total_incl_tax: decimal(base_price * f64::from(qty) + base_tax_amount),
            tax_amount: decimal(tax_amount),
            base_tax_amount: decimal(base_tax_amount),
            discount_amount: decimal(share(order_item.discount_amount.as_ref())?),
            base_discount_amount: decimal(share(order_item.base_discount_amount.as_ref())?),
            product_id: order_item.product_id,
            product_type: order_item.product_type.clone(),
            additional: order_item.additional.clone(),
        })
        .await?;

        if is_composite(&order_item) {
            for mut child in children_of(&order_item).await? {
                let final_qty = match child.qty_ordered.filter(|qty| *qty != 0) {
                    Some(child_qty) => divide(f64::from(child_qty), qty_ordered)? * f64::from(qty),
                    None => f64::from(qty),
                };

                create!(InvoiceItem {
                    invoice_id: invoice.id,
                    order_item_id: child.id,
                    parent_id: invoice_item.id,
                    name: child.name.clone(),
                    sku: child.sku.clone(),
                    qty: whole(final_qty),
                    price: child.price.clone(),
                    base_price: child.base_price.clone(),
                    total: decimal(float(&child.price) * final_qty),
                    base_total: decimal(float(&child.base_price) * final_qty),
                    tax_amount: decimal(0.0),
                    base_tax_amount: decimal(0.0),
                    discount_amount: decimal(0.0),
                    base_discount_amount: decimal(0.0),
                    product_id: child.product_id,
                    product_type: child.product_type.clone(),
                    additional: child.additional.clone(),
                })
                .await?;

                if !child.is_stockable()
                    && shows_quantity_box(&child)
                    && let Some(product) = product_of(&child).await?
                {
                    update_product_inventory(&invoice, product, final_qty, 0).await?;
                }

                order_items::collect_totals(&mut child).await?;
            }
        } else if !order_item.is_stockable()
            && shows_quantity_box(&order_item)
            && let Some(product) = product_of(&order_item).await?
        {
            update_product_inventory(&invoice, product, f64::from(qty), 0).await?;
        }

        order_items::collect_totals(&mut order_item).await?;

        downloadable_link_purchased::update_status(&order_item, "available").await?;
    }

    let invoice = collect_totals(invoice).await?;

    orders::collect_totals(&order).await?;

    orders::update_order_status(&order, order_state).await?;

    InvoiceSaved {
        invoice: invoice.clone(),
    }
    .dispatch()
    .await?;

    Ok(invoice)
}

/// Port of `InvoiceRepository::collectTotals`: the invoice's amounts, summed from its items, with
/// the order's shipping on the order's first invoice only.
pub async fn collect_totals(mut invoice: Invoice) -> laravel::Result<Invoice> {
    let (mut sub_total, mut base_sub_total) = (0.0, 0.0);
    let (mut sub_total_incl_tax, mut base_sub_total_incl_tax) = (0.0, 0.0);
    let (mut tax_amount, mut base_tax_amount) = (0.0, 0.0);
    let (mut discount_amount, mut base_discount_amount) = (0.0, 0.0);

    for item in InvoiceItem::query()
        .filter(InvoiceItem::invoice_id.eq(invoice.id))
        .filter(InvoiceItem::parent_id.is_null())
        .order_by(InvoiceItem::id)
        .get()
        .await?
    {
        tax_amount += float_or_zero(item.tax_amount.as_ref());
        base_tax_amount += float_or_zero(item.base_tax_amount.as_ref());

        discount_amount += float_or_zero(item.discount_amount.as_ref());
        base_discount_amount += float_or_zero(item.base_discount_amount.as_ref());

        sub_total += float(&item.total);
        base_sub_total += float(&item.base_total);

        sub_total_incl_tax += float(&item.total_incl_tax);
        base_sub_total_incl_tax += float(&item.base_total_incl_tax);
    }

    let order = Order::find_or_fail(invoice.order_id.unwrap_or_default()).await?;
    let order_invoices = Invoice::query()
        .filter(Invoice::order_id.eq(order.id))
        .order_by(Invoice::id)
        .get()
        .await?;

    let mut shipping_amount = float_or_zero(order.shipping_amount.as_ref());
    let mut shipping_amount_incl_tax = float(&order.shipping_amount_incl_tax);
    let mut base_shipping_amount = float_or_zero(order.base_shipping_amount.as_ref());
    let mut base_shipping_amount_incl_tax = float(&order.base_shipping_amount_incl_tax);

    discount_amount += float_or_zero(order.shipping_discount_amount.as_ref());
    base_discount_amount += float_or_zero(order.base_shipping_discount_amount.as_ref());

    // `if ($order->shipping_tax_amount)` reads a decimal string, truthy as the column is never
    // null, so the order's shipping tax always lands on the invoice first.
    let mut shipping_tax_amount = float(&order.shipping_tax_amount);
    let mut base_shipping_tax_amount = float(&order.base_shipping_tax_amount);

    tax_amount += float(&order.shipping_tax_amount);
    base_tax_amount += float(&order.base_shipping_tax_amount);

    for previous in &order_invoices {
        if float(&previous.shipping_tax_amount) != 0.0 {
            shipping_tax_amount = 0.0;
            base_shipping_tax_amount = 0.0;

            tax_amount -= float(&order.shipping_tax_amount);
            base_tax_amount -= float(&order.base_shipping_tax_amount);
        }
    }

    if order.shipping_amount.is_some() {
        for previous in &order_invoices {
            if float_or_zero(previous.shipping_amount.as_ref()) != 0.0 {
                shipping_amount = 0.0;
                base_shipping_amount = 0.0;
                shipping_amount_incl_tax = 0.0;
                base_shipping_amount_incl_tax = 0.0;
            }

            if previous.id != invoice.id {
                discount_amount -= float_or_zero(order.shipping_discount_amount.as_ref());
                base_discount_amount -= float_or_zero(order.base_shipping_discount_amount.as_ref());
            }
        }
    }

    update!(invoice {
        sub_total: decimal(sub_total),
        base_sub_total: decimal(base_sub_total),
        sub_total_incl_tax: decimal(sub_total_incl_tax),
        base_sub_total_incl_tax: decimal(base_sub_total_incl_tax),
        tax_amount: decimal(tax_amount),
        base_tax_amount: decimal(base_tax_amount),
        shipping_tax_amount: decimal(shipping_tax_amount),
        base_shipping_tax_amount: decimal(base_shipping_tax_amount),
        discount_amount: decimal(discount_amount),
        base_discount_amount: decimal(base_discount_amount),
        shipping_amount: decimal(shipping_amount),
        shipping_amount_incl_tax: decimal(shipping_amount_incl_tax),
        base_shipping_amount: decimal(base_shipping_amount),
        base_shipping_amount_incl_tax: decimal(base_shipping_amount_incl_tax),
        grand_total: decimal(sub_total + tax_amount + shipping_amount - discount_amount),
        base_grand_total: decimal(base_sub_total + base_tax_amount + base_shipping_amount - base_discount_amount),
    })
    .await?;

    Ok(invoice)
}

/// Port of `Webkul\Sales\Repositories\InvoiceRepository::updateState`: moves the invoice to the
/// state.
pub async fn update_state(invoice: &Invoice, state: &str) -> laravel::Result<()> {
    update!(Invoice::query().filter(Invoice::id.eq(invoice.id)) { state: state }).await?;

    Ok(())
}

/// Port of `InvoiceItemRepository::updateProductInventory`: moves the invoiced quantity of a
/// product that ships nothing out of what its order reserved and out of the channel's sources,
/// the most stocked first.
async fn update_product_inventory(
    invoice: &Invoice,
    product: Product,
    qty: f64,
    vendor_id: u32,
) -> laravel::Result<()> {
    if !manages_stock(&product).await? {
        return Ok(());
    }

    let channel_id = match invoice.order_id {
        Some(order_id) => Order::find_or_fail(order_id).await?.channel_id.unwrap_or_default(),
        None => 0,
    };

    if let Some(mut ordered_inventory) = ProductOrderedInventory::query()
        .filter(ProductOrderedInventory::product_id.eq(product.id))
        .filter(ProductOrderedInventory::channel_id.eq(channel_id))
        .first()
        .await?
    {
        let ordered_qty = whole((f64::from(ordered_inventory.qty) - qty).max(0.0));

        update!(ordered_inventory { qty: ordered_qty }).await?;
    }

    let mut qty = qty;

    for mut inventory in channel_inventories(product.id, channel_id, Some(vendor_id)).await? {
        if f64::from(inventory.qty) >= qty {
            let left = whole(f64::from(inventory.qty) - qty);
            update!(inventory { qty: left }).await?;

            break;
        }

        qty -= f64::from(inventory.qty);

        update!(inventory { qty: 0 }).await?;
    }

    ProductUpdated { product }.dispatch().await?;

    Ok(())
}

/// `view('shop::customers.account.orders.pdf', compact('invoice', 'orderCurrencyCode'))->render()`:
/// the markup an invoice is printed from, given the invoice as [`invoice_data`] loads it.
pub fn pdf_markup(invoice: &Value) -> laravel::Result<String> {
    Ok(view(
        "shop.customers.account.orders.pdf",
        data! {
            "invoice" => invoice,
            "orderCurrencyCode" => &invoice["order"]["order_currency_code"],
        },
    )
    .render()?
    .into_string())
}

/// `'invoice-'.$invoice->created_at->format('d-m-Y')`: the name an invoice's PDF is printed as.
pub fn pdf_file_name(invoice: &Invoice) -> laravel::Result<String> {
    let created_at = invoice
        .created_at
        .ok_or_else(|| laravel::Error::msg("The invoice has no creation time."))?;

    Ok(format!(
        "invoice-{}",
        php::date("d-m-Y", &created_at.in_tz(&php::timezone())?)
    ))
}

/// The admin's and the customer's `printInvoice`: the invoice downloaded as a PDF through
/// `PDFHandler::downloadPDF`.
pub async fn download_pdf(invoice: &Invoice) -> laravel::Result<Response> {
    share_countries().await?;

    let markup = pdf_markup(&invoice_data(invoice).await?)?;

    pdf_handler::download_pdf(&markup, Some(&pdf_file_name(invoice)?))
}
