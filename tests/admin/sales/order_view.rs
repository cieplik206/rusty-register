//! Not a port: the order page with the shipment and refund forms it renders for an invoiced
//! order, whose sources' stock and shipping amounts come from the order's data.

use app::models::product::ProductInventory;
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

use crate::support::order::{OrderItemEntry, create_order, invoice_order};
use crate::support::product::create_simple_product;
use crate::support::{
    admin_session, assert_screen_source_contains, login_as_admin, page_props, route_with, values_under,
};

#[laravel::test]
async fn should_render_the_shipment_and_refund_forms_of_an_invoiced_order(app: Application) -> laravel::Result<()> {
    let product = create_simple_product(json!({})).await?;
    update!(ProductInventory::query().filter(ProductInventory::product_id.eq(product.id)) { qty: 7 }).await?;

    let order = create_order(
        json!({ "base_shipping_amount": 10, "shipping_amount": 10 }),
        vec![OrderItemEntry::with(Some(product), json!({ "qty_ordered": 2 }))],
        None,
    )
    .await?;
    invoice_order(&order, Vec::new(), None, None).await?;

    let admin = login_as_admin().await?;

    let response = app
        .get(route_with("admin.sales.orders.view", vec![order.id.into()]))
        .with_session(admin_session(&admin))
        .await;

    response.assert_ok();
    let props = page_props(&response);

    // The shipment form lists each source with the stock the page hands it.
    assert!(
        values_under(&props, "inventory_source_qtys").iter().any(|qtys| qtys
            .as_object()
            .is_some_and(|qtys| qtys.values().any(|qty| qty == &json!(7)))),
        "the shipment form lists a source holding 7"
    );
    assert_screen_source_contains(
        "Admin/Sales/Orders/View",
        "{{ $t('admin::app.sales.shipments.create.qty-available') }} :",
    );

    // The refund form caps the shipping refund at what was invoiced and not refunded yet.
    let order = &props["order"];
    let number = |value: &serde_json::Value| {
        value
            .as_f64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
    };
    assert_eq!(
        number(&order["base_shipping_invoiced"]).unwrap_or_default()
            - number(&order["base_shipping_refunded"]).unwrap_or_default(),
        10.0,
        "the refund form caps the shipping refund at what was invoiced"
    );
    assert_screen_source_contains(
        "Admin/Sales/Orders/View",
        "'required|min_value:0|max_value:', $str(($number($page.props.order?.base_shipping_invoiced) - $number($page.props.order?.base_shipping_refunded)))",
    );
    Ok(())
}
