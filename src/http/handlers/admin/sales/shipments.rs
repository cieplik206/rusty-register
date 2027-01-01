//! Port of `Webkul\Admin\Http\Controllers\Sales\ShipmentController`.

use laravel::prelude::*;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Value, json};

use super::view_data;
use crate::admin::data_grids::sales::shipments::OrderShipmentDataGrid;
use crate::http::handlers::admin::catalog::request_all;
use crate::http::handlers::admin::settings::datagrid;
use crate::http::input::Submitted;
use crate::models::product::ProductInventory;
use crate::models::sales::{Order, OrderItem, Shipment};
use crate::sales::reservations;
use crate::sales::shipments::{self, NewShipment, NewShipmentItems};
use crate::support::core::config::display;
use crate::support::routes;
use crate::support::translator::trans;

/// `admin.sales.shipments.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(OrderShipmentDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.sales.shipments.index", json!({})).into_response())
}

/// `shipment.items.*.*`: `required|numeric|min:0` on every quantity of every inventory source.
struct SourceQuantities;

impl ValidationRule for SourceQuantities {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let quantities: Vec<&InputValue> = match field.value.map(Submitted::of) {
            Some(Submitted::Object(sources)) => sources.values().collect(),
            Some(Submitted::Array(sources)) => sources.iter().collect(),
            _ => return Ok(()),
        };

        for qty in quantities {
            let valid = match Submitted::of(qty) {
                Submitted::Number(number) => number.as_f64().is_some_and(|number| number >= 0.0),
                Submitted::String(text) => {
                    crate::support::php::is_numeric(text)
                        && text.trim().parse::<f64>().is_ok_and(|number| number >= 0.0)
                }
                _ => false,
            };

            if !valid {
                return Err(field.reject(trans("validation.numeric", &[])));
            }
        }

        Ok(())
    }
}

#[laravel::input]
pub struct StoreShipment {}

impl ValidatesRequest for StoreShipment {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules
            .field("shipment.source", [Rule::required()])
            .keyed("shipment.items")
            .each_value("shipment.items", [Rule::custom(SourceQuantities)]))
    }
}

/// `(int) $value`, `(float)` where the quantity is compared.
fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .or_else(|| display(value).trim().parse().ok())
        .unwrap_or_default()
}

/// `admin.sales.shipments.store`.
pub async fn store(session: Session, Params(order_id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    let order = Order::find_or_fail(order_id).await?;

    if !order.can_ship().await? {
        session.flash("error", trans("admin::app.sales.shipments.create.order-error", &[]));

        return Ok(Redirect::back());
    }

    if reservations::blocks_fulfillment(order.id).await?.is_some() {
        session.flash(
            "error",
            trans("admin::app.sales.shipments.create.reservation-unconfirmed", &[]),
        );

        return Ok(Redirect::back());
    }

    request.validate::<StoreShipment>().await?;

    let input = request_all();
    let shipment = &input["shipment"];

    let items: Vec<(String, Value)> = match &shipment["items"] {
        Value::Object(items) => items
            .iter()
            .map(|(id, sources)| (id.clone(), sources.clone()))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(id, sources)| (id.to_string(), sources.clone()))
            .collect(),
        _ => Vec::new(),
    };

    if !owns_items(&order, &items).await? {
        session.flash(
            "error",
            trans("admin::app.sales.shipments.create.quantity-invalid", &[]),
        );

        return Ok(Redirect::back());
    }

    let source = display(&shipment["source"]);
    let Some(items) = inventory_validated(&source, items).await? else {
        session.flash(
            "error",
            trans("admin::app.sales.shipments.create.quantity-invalid", &[]),
        );

        return Ok(Redirect::back());
    };

    shipments::create(
        NewShipment {
            order_id,
            shipment: NewShipmentItems {
                source: source.parse().unwrap_or_default(),
                carrier_title: display(&shipment["carrier_title"]),
                track_number: display(&shipment["track_number"]),
                items: items
                    .iter()
                    .map(|(id, sources)| {
                        let sources = match sources {
                            Value::Object(sources) => sources
                                .iter()
                                .map(|(source_id, qty)| (source_id.parse().unwrap_or_default(), number(qty) as i32))
                                .collect(),
                            _ => Vec::new(),
                        };

                        (id.parse().unwrap_or_default(), sources)
                    })
                    .collect(),
            },
            vendor_id: None,
        },
        None,
    )
    .await?;

    session.flash("success", trans("admin::app.sales.shipments.create.success", &[]));

    Ok(Redirect::to(routes::url(
        "admin.sales.orders.view",
        vec![order_id.into()],
    )?))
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
        .all(|(id, _)| id.parse::<u32>().is_ok_and(|id| owned.contains(&id))))
}

/// `$product->inventories()->where('inventory_source_id', $sourceId)->sum('qty')`.
async fn available_qty(product_id: Option<u32>, source_id: &str) -> laravel::Result<f64> {
    let Some(product_id) = product_id else {
        return Ok(0.0);
    };

    let quantities: Vec<i32> = ProductInventory::query()
        .filter(ProductInventory::product_id.eq(product_id))
        .filter(ProductInventory::inventory_source_id.eq(source_id.parse::<u32>().unwrap_or_default()))
        .pluck(ProductInventory::qty)
        .await?;

    Ok(quantities.into_iter().map(f64::from).sum())
}

/// `isInventoryValidate($data)`: whether every quantity asked for is left to ship and held by the
/// source, at least one being more than zero; the items asking for none are dropped.
async fn inventory_validated(
    source_id: &str,
    items: Vec<(String, Value)>,
) -> laravel::Result<Option<Vec<(String, Value)>>> {
    let mut valid = false;
    let mut kept = Vec::new();

    for (item_id, sources) in items {
        let qty = number(&sources[source_id.to_owned()]);

        if qty as i64 == 0 {
            continue;
        }

        let order_item = OrderItem::find_or_fail(item_id.parse::<u32>().unwrap_or_default()).await?;

        if f64::from(order_item.qty_to_ship()) < qty {
            return Ok(None);
        }

        if crate::product::types::is_composite(order_item.r#type.as_deref().unwrap_or_default()) {
            for child in OrderItem::query()
                .filter(OrderItem::parent_id.eq(Some(order_item.id)))
                .get()
                .await?
            {
                let Some(child_qty) = child.qty_ordered.filter(|qty| *qty != 0) else {
                    continue;
                };

                let final_qty = f64::from(child_qty) / f64::from(order_item.qty_ordered.unwrap_or(0)) * qty;

                if f64::from(child.qty_to_ship()) < final_qty
                    || available_qty(child.product_id, source_id).await? < final_qty
                {
                    return Ok(None);
                }
            }
        } else if f64::from(order_item.qty_to_ship()) < qty
            || available_qty(order_item.product_id, source_id).await? < qty
        {
            return Ok(None);
        }

        valid = true;
        kept.push((item_id, sources));
    }

    Ok(valid.then_some(kept))
}

/// `admin.sales.shipments.view`.
pub async fn show(Params(id): Params<u32>) -> laravel::Result<Response> {
    let shipment = Shipment::find_or_fail(id).await?;

    view_data::load_countries().await?;

    Ok(crate::admin_ui::page(
        "admin.sales.shipments.view",
        json!({ "shipment": view_data::shipment_data(&shipment).await? }),
    )
    .into_response())
}
