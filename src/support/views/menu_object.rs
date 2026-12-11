//! `menu()` in templates: the `Webkul\Core\Menu` singleton and its `MenuItem`s.

use std::sync::{Arc, Mutex};

use minijinja::value::{Object, ObjectRepr, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use crate::support::core;
use crate::support::menu::{Menu, MenuItem};

/// The menu, built once per request as Laravel's singleton: the header and the sidebar render
/// apart but change the same items.
#[derive(Debug, Default)]
pub struct MenuObject(Arc<Mutex<Menu>>);

/// `menu()`.
pub fn menu(state: &State) -> Value {
    Value::from_dyn_object(state.get_or_set_temp_object("bagisto::menu", || {
        MenuObject(core::try_current().map(|core| core.menu()).unwrap_or_default())
    }))
}

impl Object for MenuObject {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let mut menu = self
            .0
            .lock()
            .map_err(|_| Error::new(ErrorKind::InvalidOperation, "the menu is poisoned"))?;

        match method {
            "getItems" => {
                let (area,): (&str,) = from_args(args)?;
                let items = menu.items(area).map_err(failed)?;
                Ok(item_values(items, menu.current_key()))
            }
            "getCurrentActiveMenu" => {
                let (area,): (&str,) = from_args(args)?;
                let item = menu.current_active_menu(area).map_err(failed)?;
                let current_key = menu.current_key().to_owned();
                Ok(item.map_or_else(
                    || Value::from(()),
                    |item| Value::from_object(MenuItemObject { item, current_key }),
                ))
            }
            "getCurrentKey" => Ok(Value::from(menu.current_key())),
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("menu()->{method}() is not ported yet"),
            )),
        }
    }
}

/// A `MenuItem`, which knows the menu's current key for `isActive()`.
#[derive(Debug)]
struct MenuItemObject {
    item: MenuItem,
    current_key: String,
}

impl Object for MenuItemObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Plain
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        let item = &self.item;
        match key.as_str()? {
            "key" => Some(Value::from(item.key.as_str())),
            "name" => Some(Value::from(item.name.as_str())),
            "route" => Some(Value::from(item.route.as_str())),
            "sort" => Some(Value::from(item.sort)),
            "icon" => Some(Value::from(item.icon.as_str())),
            "children" => Some(self.children()),
            _ => None,
        }
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let () = from_args(args)?;
        let item = &self.item;

        Ok(match method {
            "getName" => Value::from(item.name.as_str()),
            "getIcon" => Value::from(item.icon.as_str()),
            "getRoute" => Value::from(item.route.as_str()),
            "getUrl" => Value::from(item.url()),
            "getKey" => Value::from(item.key.as_str()),
            "haveChildren" => Value::from(item.have_children()),
            "getChildren" => self.children(),
            "isActive" => Value::from(!self.current_key.is_empty() && item.is_active(&self.current_key)),
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("MenuItem::{method}() is not ported yet"),
                ));
            }
        })
    }
}

impl MenuItemObject {
    fn children(&self) -> Value {
        item_values(self.item.children.clone(), &self.current_key)
    }
}

fn item_values(items: Vec<MenuItem>, current_key: &str) -> Value {
    Value::from_iter(items.into_iter().map(|item| {
        Value::from_object(MenuItemObject {
            item,
            current_key: current_key.to_owned(),
        })
    }))
}

fn failed(error: laravel::Error) -> Error {
    Error::new(ErrorKind::InvalidOperation, error.to_string())
}
