//! Ports of `Webkul\DataGrid\Action` and `Webkul\DataGrid\MassAction`.

use std::fmt;
use std::sync::Arc;

use serde_json::Value;

use super::column::Row;

/// A closure computing a value of a row (an action's `url` or `title`).
pub type RowValue = Arc<dyn Fn(&Row) -> Value + Send + Sync>;

/// A value an action holds as given, or a closure the grid calls with each row.
#[derive(Clone)]
pub enum Computed {
    Value(Value),
    Closure(RowValue),
}

impl Computed {
    pub fn closure(closure: impl Fn(&Row) -> Value + Send + Sync + 'static) -> Self {
        Self::Closure(Arc::new(closure))
    }

    /// Whether both are the same value, or the same closure.
    pub fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Value(a), Self::Value(b)) => a == b,
            (Self::Closure(a), Self::Closure(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Computed {
    /// The value for a row: the closure's result, or the value itself.
    pub fn resolve(&self, row: &Row) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Closure(closure) => closure(row),
        }
    }

    /// How `json_encode` writes it: a closure is an empty object.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Closure(_) => Value::Object(serde_json::Map::new()),
        }
    }
}

impl ActionArray {
    /// The array as the grid's payload encodes it.
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "index": self.index,
            "icon": self.icon,
            "title": self.title.to_json(),
            "method": self.method,
            "url": self.url.to_json(),
        })
    }
}

impl fmt::Debug for Computed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value(value) => write!(f, "{value}"),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

/// `Webkul\DataGrid\Action`.
#[derive(Clone, Debug)]
pub struct Action {
    pub index: String,
    pub icon: Value,
    pub title: Computed,
    pub method: String,
    pub url: Computed,
    /// Only a closure decides visibility; any other value (`false` included) is ignored.
    pub condition: Option<Computed>,
}

/// `Action::toArray()`: the action without its condition.
#[derive(Clone, Debug)]
pub struct ActionArray {
    pub index: String,
    pub icon: Value,
    pub title: Computed,
    pub method: String,
    pub url: Computed,
}

impl Action {
    /// `isVisible($record)`: the condition closure's result cast to a boolean, or `true` when the
    /// action has no condition closure.
    pub fn is_visible(&self, record: &Row) -> bool {
        match &self.condition {
            Some(Computed::Closure(condition)) => crate::support::core::config::is_truthy(&condition(record)),
            _ => true,
        }
    }

    /// `toArray()`.
    pub fn to_array(&self) -> ActionArray {
        ActionArray {
            index: self.index.clone(),
            icon: self.icon.clone(),
            title: self.title.clone(),
            method: self.method.clone(),
            url: self.url.clone(),
        }
    }
}

/// `Webkul\DataGrid\MassAction`.
#[derive(Clone, Debug)]
pub struct MassAction {
    pub icon: String,
    pub title: String,
    pub method: String,
    pub url: Value,
    pub options: Vec<Value>,
}

impl MassAction {
    /// `new MassAction(...)` without options.
    pub fn new(icon: &str, title: &str, method: &str, url: impl Into<Value>) -> Self {
        Self {
            icon: icon.to_owned(),
            title: title.to_owned(),
            method: method.to_owned(),
            url: url.into(),
            options: Vec::new(),
        }
    }

    /// `toArray()`.
    pub fn to_array(&self) -> Value {
        serde_json::json!({
            "icon": self.icon,
            "title": self.title,
            "method": self.method,
            "url": self.url,
            "options": self.options,
        })
    }
}

/// What `addAction` takes: the PHP action array (`index`, `icon`, `title`, `method`, `url`,
/// `condition`).
#[derive(Clone, Default)]
pub struct ActionDefinition {
    pub index: Option<String>,
    pub icon: Option<Value>,
    pub title: Option<Computed>,
    pub method: Option<String>,
    pub url: Option<Computed>,
    pub condition: Option<Computed>,
}

/// What `addMassAction` takes: the PHP mass action array (`icon`, `title`, `method`, `url`,
/// `options`).
#[derive(Clone, Debug, Default)]
pub struct MassActionDefinition {
    pub icon: Option<String>,
    pub title: Option<String>,
    pub method: Option<String>,
    pub url: Option<Value>,
    pub options: Option<Vec<Value>>,
}
