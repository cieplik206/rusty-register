//! An Eloquent relation templates query further, as `$channel->locales()->orderBy('name')->get()`:
//! the related rows, with the query builder methods the views chain on them.

use std::cmp::Ordering;
use std::sync::Arc;

use minijinja::value::{Enumerator, Object, ObjectRepr, Value, from_args};
use minijinja::{Error, ErrorKind, State};

use super::display;

pub fn relation_value(rows: Vec<Value>) -> Value {
    Value::from_object(Relation(rows))
}

#[derive(Debug)]
pub struct Relation(Vec<Value>);

impl Object for Relation {
    fn repr(self: &Arc<Self>) -> ObjectRepr {
        ObjectRepr::Seq
    }

    fn get_value(self: &Arc<Self>, key: &Value) -> Option<Value> {
        self.0.get(key.as_usize()?).cloned()
    }

    fn enumerate(self: &Arc<Self>) -> Enumerator {
        Enumerator::Seq(self.0.len())
    }

    fn call_method(self: &Arc<Self>, _state: &State<'_, '_>, method: &str, args: &[Value]) -> Result<Value, Error> {
        let rows = &self.0;

        Ok(match method {
            "orderBy" => {
                let (column, direction): (&str, Option<&str>) = from_args(args)?;
                let descending = direction.is_some_and(|direction| direction.eq_ignore_ascii_case("desc"));

                let mut sorted = rows.clone();
                sorted.sort_by(|a, b| {
                    let ordering = compare(&attribute(a, column), &attribute(b, column));

                    if descending { ordering.reverse() } else { ordering }
                });

                relation_value(sorted)
            }
            "where" => {
                let (column, operator, value): (&str, Value, Option<Value>) = from_args(args)?;
                let (operator, value) = match value {
                    Some(value) => (display(&operator), value),
                    None => ("=".to_owned(), operator),
                };

                let filtered = rows
                    .iter()
                    .filter(|row| matches(&attribute(row, column), &operator, &value))
                    .cloned()
                    .collect();

                relation_value(filtered)
            }
            "get" | "all" => relation_value(rows.clone()),
            "first" => rows.first().cloned().unwrap_or(Value::from(())),
            "value" => {
                let (column,): (&str,) = from_args(args)?;
                rows.first().map_or(Value::from(()), |row| attribute(row, column))
            }
            "pluck" => {
                let (column,): (&str,) = from_args(args)?;
                Value::from(rows.iter().map(|row| attribute(row, column)).collect::<Vec<_>>())
            }
            "count" => Value::from(rows.len()),
            "isEmpty" => Value::from(rows.is_empty()),
            "isNotEmpty" | "exists" => Value::from(!rows.is_empty()),
            _ => {
                return Err(Error::new(
                    ErrorKind::UnknownMethod,
                    format!("the relation has no method {method}"),
                ));
            }
        })
    }
}

fn attribute(row: &Value, column: &str) -> Value {
    row.get_attr(column).unwrap_or_default()
}

/// MySQL's comparison under its default case-insensitive collation: numbers by value, the rest
/// as text.
fn compare(a: &Value, b: &Value) -> Ordering {
    match (a.as_i64(), b.as_i64()) {
        (Some(a), Some(b)) => a.cmp(&b),
        _ => display(a).to_lowercase().cmp(&display(b).to_lowercase()),
    }
}

fn matches(found: &Value, operator: &str, value: &Value) -> bool {
    let ordering = compare(found, value);

    match operator {
        "=" | "==" => ordering == Ordering::Equal,
        "!=" | "<>" => ordering != Ordering::Equal,
        "<" => ordering == Ordering::Less,
        "<=" => ordering != Ordering::Greater,
        ">" => ordering == Ordering::Greater,
        ">=" => ordering != Ordering::Less,
        _ => false,
    }
}
