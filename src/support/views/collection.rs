//! Laravel collection methods the converted views call on their data.

use minijinja::Error;
use minijinja::value::{Value, ValueKind};

/// `collect($value)->first()`: the first item, null for no items.
pub fn php_first(value: Value) -> Result<Value, Error> {
    match value.kind() {
        ValueKind::Undefined | ValueKind::None => Ok(Value::from(())),
        ValueKind::Map => match value.try_iter()?.next() {
            Some(key) => value.get_item(&key),
            None => Ok(Value::from(())),
        },
        ValueKind::Seq | ValueKind::Iterable => Ok(value.try_iter()?.next().unwrap_or(Value::from(()))),
        // `collect('x')` wraps a scalar in a one-item collection.
        _ => Ok(value),
    }
}
