//! A translatable Eloquent model as views read it: its attributes, and `translate($locale)`
//! (`Astrotomic\Translatable\Translatable::translate`) over its translations.

use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value, from_args};
use minijinja::{Error, ErrorKind, State};
use serde_json::Map;

#[derive(Debug)]
pub struct TranslatableObject {
    attributes: Map<String, serde_json::Value>,
    translations: Vec<Map<String, serde_json::Value>>,
}

impl TranslatableObject {
    pub fn new(attributes: Map<String, serde_json::Value>, translations: Vec<Map<String, serde_json::Value>>) -> Self {
        Self {
            attributes,
            translations,
        }
    }

    pub fn into_value(self) -> Value {
        Value::from_object(self)
    }
}

impl Object for TranslatableObject {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Map
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.attributes.get(key.as_str()?).map(Value::from_serialize)
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Values(self.attributes.keys().map(|key| Value::from(key.as_str())).collect())
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "translate" => {
                let (locale,): (String,) = from_args(args)?;

                Ok(self
                    .translations
                    .iter()
                    .find(|translation| translation.get("locale").and_then(|code| code.as_str()) == Some(&locale))
                    .map_or(Value::from(()), Value::from_serialize))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("{method}() is not ported for translatable models"),
            )),
        }
    }
}
