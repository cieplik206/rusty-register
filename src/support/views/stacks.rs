//! Blade's `@push`, `@pushOnce`, `@prepend` and `@stack`.
//!
//! Converted templates push with a call block, `{% call push("scripts") %}...{% endcall %}`. Stacks
//! live in the render's state, which macros and includes share, so a layout macro that renders
//! its `caller()` before its `<head>` sees every push of the page, as a Blade layout component does.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use minijinja::value::{Kwargs, Object, Value};
use minijinja::{Error, State};

const STACKS: &str = "bagisto::stacks";

#[derive(Debug, Default)]
struct Stacks {
    inner: Mutex<StackContents>,
}

#[derive(Debug, Default)]
struct StackContents {
    pushes: BTreeMap<String, Vec<String>>,
    prepends: BTreeMap<String, Vec<String>>,
    once: BTreeSet<String>,
    sections: BTreeMap<String, String>,
}

impl Object for Stacks {}

/// The name under which a component's render receives its parent's stacks.
pub const SHARED: &str = "__stacks";

fn stacks(state: &State) -> Arc<Stacks> {
    if let Some(shared) = state.lookup(SHARED)
        && let Some(stacks) = shared.downcast_object::<Stacks>()
    {
        return stacks;
    }

    state.get_or_set_temp_object(STACKS, Stacks::default)
}

/// The render's stacks, to hand to a nested render.
pub fn shared(state: &State) -> Value {
    Value::from_dyn_object(stacks(state))
}

fn content(state: &State, kwargs: &Kwargs) -> Result<String, Error> {
    let caller: Value = kwargs.get("caller")?;
    kwargs.assert_all_used()?;
    Ok(caller.call(state, &[])?.to_string())
}

pub fn push(state: &State, name: &str, kwargs: Kwargs) -> Result<Value, Error> {
    let content = content(state, &kwargs)?;
    let stacks = stacks(state);
    let mut inner = stacks.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.pushes.entry(name.to_owned()).or_default().push(content);
    Ok(Value::from(""))
}

/// `@pushOnce('scripts')`: the converter gives each directive a key from its file and position.
pub fn push_once(state: &State, name: &str, key: &str, kwargs: Kwargs) -> Result<Value, Error> {
    let stacks = stacks(state);
    let first = stacks
        .inner
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .once
        .insert(key.to_owned());

    if !first {
        let _: Value = kwargs.get("caller")?;
        return Ok(Value::from(""));
    }

    push(state, name, kwargs)
}

pub fn prepend(state: &State, name: &str, kwargs: Kwargs) -> Result<Value, Error> {
    let content = content(state, &kwargs)?;
    let stacks = stacks(state);
    let mut inner = stacks.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.prepends.entry(name.to_owned()).or_default().insert(0, content);
    Ok(Value::from(""))
}

pub fn stack(state: &State, name: &str) -> Value {
    let stacks = stacks(state);
    let inner = stacks.inner.lock().unwrap_or_else(PoisonError::into_inner);
    let mut html = String::new();
    for content in inner.prepends.get(name).into_iter().flatten() {
        html.push_str(content);
    }
    for content in inner.pushes.get(name).into_iter().flatten() {
        html.push_str(content);
    }
    Value::from_safe_string(html)
}

/// `@section('name') .. @endsection`: the first definition wins, as when a child view's section
/// overrides its layout's.
pub fn section(state: &State, name: &str, kwargs: Kwargs) -> Result<Value, Error> {
    let content = content(state, &kwargs)?;
    let stacks = stacks(state);
    let mut inner = stacks.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.sections.entry(name.to_owned()).or_insert(content);
    Ok(Value::from(""))
}

/// `@yield('name', $default)`.
pub fn yield_section(state: &State, name: &str, default: Option<Value>) -> Value {
    let stacks = stacks(state);
    let inner = stacks.inner.lock().unwrap_or_else(PoisonError::into_inner);
    match inner.sections.get(name) {
        Some(content) => Value::from_safe_string(content.clone()),
        None => default.unwrap_or(Value::from("")),
    }
}

/// `@once .. @endonce`: renders its content the first time the key comes up in a render.
pub fn render_once(state: &State, key: &str, kwargs: Kwargs) -> Result<Value, Error> {
    let stacks = stacks(state);
    let first = stacks
        .inner
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .once
        .insert(format!("@once:{key}"));
    if !first {
        let _: Value = kwargs.get("caller")?;
        return Ok(Value::from(""));
    }
    Ok(Value::from_safe_string(content(state, &kwargs)?))
}
