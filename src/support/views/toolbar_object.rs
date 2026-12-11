//! `@inject('toolbar', \Webkul\Product\Helpers\Toolbar::class)` for the category and search pages.
//! The helper reads the store's settings, which a view can't await, so the handler resolves it with
//! [`toolbar_data`] for the request's `params` and the view wraps that with `toolbar_object(..)`.

use std::sync::Arc;

use minijinja::value::{Object, Value, from_args};
use minijinja::{Error, ErrorKind, State};
use serde_json::{Map, json};

use crate::product::toolbar::{self, SortOrder};

fn order_value(order: &SortOrder) -> serde_json::Value {
    json!({
        "title": order.title,
        "value": order.value,
        "sort": order.sort,
        "order": order.order,
        "position": order.position,
    })
}

/// What the toolbar answers: its options, and its order, limit and mode both without parameters
/// and for the request's `params`.
pub async fn toolbar_data(params: &Map<String, serde_json::Value>) -> laravel::Result<serde_json::Value> {
    let none = Map::new();

    Ok(json!({
        "orders": toolbar::available_orders().iter().map(order_value).collect::<Vec<_>>(),
        "limits": toolbar::available_limits().await?,
        "modes": toolbar::AVAILABLE_MODES,
        "default": {
            "order": order_value(&toolbar::order(&none).await?),
            "limit": toolbar::limit(&none).await?,
            "mode": toolbar::mode(&none).await?,
        },
        "params": {
            "order": order_value(&toolbar::order(params).await?),
            "limit": toolbar::limit(params).await?,
            "mode": toolbar::mode(params).await?,
        },
    }))
}

/// `toolbar_object(toolbarData)`.
pub fn toolbar_object(data: Value) -> Result<Value, Error> {
    let data =
        serde_json::to_value(&data).map_err(|error| Error::new(ErrorKind::InvalidOperation, error.to_string()))?;

    Ok(Value::from_object(ToolbarObject(data)))
}

#[derive(Debug)]
struct ToolbarObject(serde_json::Value);

impl ToolbarObject {
    /// The resolved value for the call's parameters: the defaults for none, else the request's.
    fn resolved(&self, args: &[Value], key: &str) -> Result<Value, Error> {
        let (params,): (Option<Value>,) = from_args(args)?;

        let empty = params
            .as_ref()
            .is_none_or(|params| params.len().unwrap_or(0) == 0 || params.is_none());
        let scope = if empty { "default" } else { "params" };

        Ok(Value::from_serialize(&self.0[scope][key]))
    }
}

impl Object for ToolbarObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "getAvailableOrders" => Ok(Value::from_serialize(&self.0["orders"])),
            "getAvailableLimits" => Ok(Value::from_serialize(&self.0["limits"])),
            "getAvailableModes" => Ok(Value::from_serialize(&self.0["modes"])),
            "getOrder" => self.resolved(args, "order"),
            "getLimit" => self.resolved(args, "limit"),
            "getMode" => self.resolved(args, "mode"),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("{method}() is not ported for the toolbar"),
            )),
        }
    }
}
