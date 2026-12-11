//! `Lang::get($key)` in templates: a translation group as it is stored, not only a line; and
//! `trans()` itself, the translator.

use std::sync::Arc;

use minijinja::value::{Object, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use crate::support::translator;

/// `lang_get(key)`: the group or line under `key` for the current locale, else the key.
pub fn lang_get(key: &str) -> Value {
    match translator::value_in(key, &translator::locale()) {
        Some(value) => Value::from_serialize(value),
        None => Value::from(key),
    }
}

/// `trans()` without a key: Laravel's translator, with the methods templates call on it.
#[derive(Debug)]
pub struct Translator;

impl Object for Translator {
    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            // `has($key, $locale, $fallback = true)`: `get(..) !== $key`.
            "has" => {
                let (key, locale, fallback): (&str, Option<&str>, Option<bool>) = from_args(args)?;
                let locale = locale.map_or_else(translator::locale, str::to_owned);

                Ok(Value::from(if fallback.unwrap_or(true) {
                    translator::value_in(key, &locale).is_some()
                } else {
                    translator::has_in(key, &locale)
                }))
            }
            // `hasForLocale($key, $locale)`: `has($key, $locale, false)`.
            "hasForLocale" => {
                let (key, locale): (&str, Option<&str>) = from_args(args)?;
                let locale = locale.map_or_else(translator::locale, str::to_owned);

                Ok(Value::from(translator::has_in(key, &locale)))
            }
            "getLocale" => Ok(Value::from(translator::locale())),
            "get" => {
                let (key,): (&str,) = from_args(args)?;

                Ok(lang_get(key))
            }
            _ => Err(Error::new(
                ErrorKind::UnknownMethod,
                format!("trans()->{method}() is not ported yet"),
            )),
        }
    }
}
