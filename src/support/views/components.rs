//! Blade components (`<x-admin::form.control-group>`), rendered by `component(..)`.
//!
//! The converter turns a component tag into a call block:
//!
//! ```jinja
//! {% call(slot) component("admin::form.control-group", {"class": "mb-4"}, slots=["title"]) %}
//!     {% if slot == "title" %}…{% else %}…default slot…{% endif %}
//! {% endcall %}
//! ```
//!
//! Like Blade, the slots render first, in the page's own state, and the component's view then
//! renders with its props, `attrs` (every other attribute), `slot` and the named slots. A Blade
//! slot's own attributes (`<x-slot:content class="p-0!">`, `$content->attributes`) come as
//! `slot_attrs={"content": {..}}` and reach the view as `slot_attrs.content`. The view sees the
//! page's session, errors and stacks, but none of its other variables.

use std::collections::HashMap;
use std::sync::OnceLock;

use minijinja::value::{Kwargs, Value, ValueKind};
use minijinja::{Error, ErrorKind, State};
use serde::Deserialize;

use super::stacks;

/// A component's view and declared props, from `resources/views/components.json`, which the
/// converter writes from each component's `@props`.
#[derive(Debug, Deserialize)]
struct Definition {
    view: String,
    #[serde(default)]
    props: Vec<(String, serde_json::Value)>,
}

static DEFINITIONS: OnceLock<HashMap<String, Definition>> = OnceLock::new();

fn definitions() -> &'static HashMap<String, Definition> {
    DEFINITIONS.get_or_init(|| {
        let path = laravel::config().app.resource_path("views/components.json");
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|contents| serde_json::from_str(&contents).ok())
            .unwrap_or_default()
    })
}

/// What a component's view reads of the page beyond its attributes: the session, the old input,
/// the errors, and the placeholder urls the page's handler worked out for `product_image()`.
const FORWARDED: [&str; 5] = [
    "laravel::session",
    "laravel::old_input",
    "errors",
    "form_errors",
    super::product_image::PLACEHOLDER_URLS,
];

pub fn component(state: &State, name: &str, data: Option<Value>, kwargs: Kwargs) -> Result<Value, Error> {
    // `@component('shop::emails.layout')` names a view rather than a registered component.
    let view_component;
    let definition = match definitions().get(name) {
        Some(definition) => definition,
        None => {
            let view = super::view_name(name);

            state
                .env()
                .get_template(&super::resolve_shop_view(&view))
                .map_err(|_| {
                    Error::new(
                        ErrorKind::TemplateNotFound,
                        format!("Unable to locate a class or view for component [{name}]."),
                    )
                })?;

            view_component = Definition {
                view,
                props: Vec::new(),
            };
            &view_component
        }
    };
    let is_view = !definitions().contains_key(name);

    let caller: Option<Value> = kwargs.get("caller")?;
    let slots: Option<Vec<String>> = kwargs.get("slots")?;
    let slot_attrs: Option<Value> = kwargs.get("slot_attrs")?;
    kwargs.assert_all_used()?;

    let mut context: HashMap<String, Value> = HashMap::new();
    for key in FORWARDED {
        if let Some(value) = state.lookup(key) {
            context.insert(key.to_owned(), value);
        }
    }
    context.insert(stacks::SHARED.to_owned(), stacks::shared(state));

    let mut attributes: Vec<(String, Value)> = Vec::new();
    let mut parent_bag = None;
    if let Some(data) = data.filter(|data| data.kind() == ValueKind::Map) {
        for key in data.try_iter()? {
            let value = data.get_item(&key)?;
            match key.as_str() {
                Some(PARENT_BAG) => parent_bag = Some(value),
                _ => attributes.push((key.to_string(), value)),
            }
        }
    }
    if let Some(bag) = parent_bag {
        attributes = merge_parent_bag(attributes, &bag)?;
    }

    for (prop, default) in &definition.props {
        let given = attributes
            .iter()
            .position(|(attribute, _)| attribute == prop || camel(attribute) == *prop)
            .map(|index| attributes.remove(index).1);
        context.insert(prop.clone(), given.unwrap_or_else(|| Value::from_serialize(default)));
    }

    // `AnonymousComponent::data()` hands every attribute to the view as a variable too, under its
    // camel-cased name; only `@props` unsets the ones it doesn't declare.
    if is_view || definition.props.is_empty() {
        for (key, value) in &attributes {
            context.insert(camel(key), value.clone());
            context.insert(key.clone(), value.clone());
        }
    }

    context.insert("attrs".to_owned(), Value::from_iter(attributes));

    let render_slot = |slot: &str| -> Result<Value, Error> {
        match &caller {
            Some(caller) => Ok(Value::from_safe_string(
                caller.call(state, &[Value::from(slot)])?.to_string().trim().to_owned(),
            )),
            None => Ok(Value::from_safe_string(String::new())),
        }
    };
    context.insert("slot".to_owned(), render_slot("")?);
    let mut attributes_of_slots: Vec<(String, Value)> = Vec::new();
    for slot in slots.unwrap_or_default() {
        context.insert(slot.clone(), render_slot(&slot)?);
        let given = match &slot_attrs {
            Some(slot_attrs) => slot_attrs.get_attr(&slot)?,
            None => Value::UNDEFINED,
        };
        let given = if given.is_undefined() {
            Value::from_iter(Vec::<(String, Value)>::new())
        } else {
            given
        };
        attributes_of_slots.push((slot, given));
    }
    context.insert("slot_attrs".to_owned(), Value::from_iter(attributes_of_slots));

    let html = super::composed_template(state.env(), &definition.view)?.render(&context)?;
    Ok(Value::from_safe_string(html))
}

/// `<x-shop::flat-picker.date {{ $attributes }}>` hands the enclosing component's attributes on;
/// the converter passes them under this key.
const PARENT_BAG: &str = "$attributes";

/// `ComponentAttributeBag::setAttributes()`: the parent's bag merged over the tag's own
/// attributes, whose `class` and `style` come first in the joined value.
fn merge_parent_bag(own: Vec<(String, Value)>, bag: &Value) -> Result<Vec<(String, Value)>, Error> {
    let mut merged = own;
    if bag.kind() != ValueKind::Map {
        return Ok(merged);
    }

    for key in bag.try_iter()? {
        let name = key.to_string();
        let mut value = bag.get_item(&key)?;
        if name == "style" {
            let style = value.to_string();
            value = Value::from(if style.ends_with(';') {
                style
            } else {
                format!("{style};")
            });
        }

        match merged.iter_mut().find(|(attribute, _)| *attribute == name) {
            Some((_, existing)) if name == "class" || name == "style" => {
                let mut parts: Vec<String> = Vec::new();
                for part in [existing.to_string(), value.to_string()] {
                    if !part.is_empty() && !parts.contains(&part) {
                        parts.push(part);
                    }
                }
                *existing = Value::from(parts.join(" "));
            }
            Some((_, existing)) => *existing = value,
            None => merged.push((name, value)),
        }
    }

    Ok(merged)
}

/// Blade passes `control-name="…"` to a prop named `controlName`.
fn camel(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut upper = false;
    for character in name.chars() {
        if character == '-' || character == '_' {
            upper = true;
        } else if upper {
            out.extend(character.to_uppercase());
            upper = false;
        } else {
            out.push(character);
        }
    }
    out
}
