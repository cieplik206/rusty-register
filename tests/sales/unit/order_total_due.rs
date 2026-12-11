//! Port of `packages/Webkul/Sales/tests/Unit/OrderTotalDueTest.php`.

use app::models::sales::Order;
use laravel::model::update;
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

use crate::support::assert_price;
use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::{create_simple_product, decimal};

/// `orderInNonBaseCurrency($qty, $price, $basePrice)`: an order placed in a currency worth twice the
/// base currency, so a figure in one can never be mistaken for the same figure in the other. PHP
/// defaults to `2, 200, 100`.
async fn order_in_non_base_currency(qty: i32, price: f64, base_price: f64) -> laravel::Result<Order> {
    let quantity = f64::from(qty);

    create_order(
        json!({
            "order_currency_code": "EUR",
            "grand_total": price * quantity,
            "base_grand_total": base_price * quantity,
        }),
        vec![OrderItemEntry::with(
            None,
            json!({
                "qty_ordered": qty,
                "price": price,
                "base_price": base_price,
                "total": price * quantity,
                "base_total": base_price * quantity,
            }),
        )],
        None,
    )
    .await
}

/// `$order->refresh()`, the loaded items included.
async fn refresh(order: &mut Order) -> laravel::Result<()> {
    order.refresh().await?;
    order.load(Order::items).await?;
    Ok(())
}

/// `(float) $order->total_due` and `(float) $order->base_total_due`.
async fn totals_due(order: &Order) -> laravel::Result<(f64, f64)> {
    Ok((
        order.total_due().await?.to_f64().unwrap_or(0.0),
        order.base_total_due().await?.to_f64().unwrap_or(0.0),
    ))
}

/// `$item->forceFill(['qty_canceled' => $qty])->save()` for the order's first item.
async fn cancel_first_item(order: &mut Order, qty: i32) -> laravel::Result<()> {
    let item = &mut order.items[0];

    update!(item {
        qty_canceled: Some(qty)
    })
    .await?;
    Ok(())
}

/// `$order->forceFill(['grand_total_invoiced' => .., 'base_grand_total_invoiced' => ..])->save()`.
async fn invoice_amounts(order: &mut Order, invoiced: f64, base_invoiced: f64) -> laravel::Result<()> {
    update!(order {
        grand_total_invoiced: Some(decimal(invoiced)),
        base_grand_total_invoiced: Some(decimal(base_invoiced)),
    })
    .await?;
    Ok(())
}

fn amount(value: &Option<Decimal>) -> f64 {
    value.as_ref().and_then(Decimal::to_f64).unwrap_or(0.0)
}

// Nothing Invoiced Or Cancelled

#[laravel::test]
async fn should_owe_the_whole_order_while_nothing_has_been_invoiced(_app: Application) -> laravel::Result<()> {
    let order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(amount(&order.grand_total), total_due, None);
    assert_price(amount(&order.base_grand_total), base_total_due, None);
    Ok(())
}

#[laravel::test]
async fn should_owe_each_currency_its_own_grand_total(_app: Application) -> laravel::Result<()> {
    let order = order_in_non_base_currency(2, 200.0, 100.0).await?;

    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(400.0, total_due, None);
    assert_price(200.0, base_total_due, None);
    Ok(())
}

// Invoiced Amounts

#[laravel::test]
async fn should_take_the_invoiced_amount_off_what_is_owed_in_each_currency(_app: Application) -> laravel::Result<()> {
    let mut order = order_in_non_base_currency(2, 200.0, 100.0).await?;

    invoice_amounts(&mut order, 200.0, 100.0).await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(200.0, total_due, None);
    assert_price(100.0, base_total_due, None);
    Ok(())
}

#[laravel::test]
async fn should_owe_nothing_once_the_whole_order_has_been_invoiced_through_the_pipeline(
    _app: Application,
) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({})).await?),
            json!({ "qty_ordered": 2 }),
        )],
        None,
    )
    .await?;

    invoice_order(&order, vec![], None, None).await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(0.0, total_due, None);
    assert_price(0.0, base_total_due, None);
    Ok(())
}

// Cancelled Quantities

#[laravel::test]
async fn should_discount_a_cancelled_quantity_at_the_price_of_the_currency_being_asked_for(
    _app: Application,
) -> laravel::Result<()> {
    let mut order = order_in_non_base_currency(2, 200.0, 100.0).await?;

    cancel_first_item(&mut order, 1).await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(200.0, total_due, None);
    assert_price(100.0, base_total_due, None);
    Ok(())
}

#[laravel::test]
async fn should_discount_a_cancelled_quantity_on_a_single_currency_order(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({}),
        vec![OrderItemEntry::with(
            Some(create_simple_product(json!({ "price": { "float_value": 100 } })).await?),
            json!({ "qty_ordered": 3 }),
        )],
        None,
    )
    .await?;

    cancel_first_item(&mut order, 1).await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(200.0, total_due, None);
    assert_price(200.0, base_total_due, None);
    Ok(())
}

#[laravel::test]
async fn should_owe_nothing_on_a_cancelled_order(_app: Application) -> laravel::Result<()> {
    let mut order = order_in_non_base_currency(2, 200.0, 100.0).await?;

    update!(order {
        status: Some(Order::STATUS_CANCELED.to_owned()),
    })
    .await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(0.0, total_due, None);
    assert_price(0.0, base_total_due, None);
    Ok(())
}

// Partly Invoiced And Partly Cancelled

#[laravel::test]
async fn should_take_both_the_invoiced_and_the_cancelled_quantity_off_what_is_owed(
    _app: Application,
) -> laravel::Result<()> {
    let mut order = order_in_non_base_currency(4, 200.0, 100.0).await?;

    invoice_amounts(&mut order, 200.0, 100.0).await?;

    cancel_first_item(&mut order, 1).await?;

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(400.0, total_due, None);
    assert_price(200.0, base_total_due, None);
    Ok(())
}

#[laravel::test]
async fn should_sum_the_cancelled_quantities_of_every_item_it_carries(_app: Application) -> laravel::Result<()> {
    let mut order = create_order(
        json!({ "grand_total": 600, "base_grand_total": 600 }),
        vec![
            OrderItemEntry::with(
                None,
                json!({ "qty_ordered": 2, "price": 100, "base_price": 100, "total": 200, "base_total": 200 }),
            ),
            OrderItemEntry::with(
                None,
                json!({ "qty_ordered": 2, "price": 200, "base_price": 200, "total": 400, "base_total": 400 }),
            ),
        ],
        None,
    )
    .await?;

    for item in order.items.iter_mut() {
        update!(item { qty_canceled: Some(1) }).await?;
    }

    refresh(&mut order).await?;
    let (total_due, base_total_due) = totals_due(&order).await?;
    assert_price(300.0, total_due, None);
    assert_price(300.0, base_total_due, None);
    Ok(())
}
