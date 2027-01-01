//! What Bagisto's test benches give every package's tests (`AdminTestBench`, `CoreAssertions`,
//! `ConfiguresSettings`), plus the Pest assertions Laravel for Rust spells differently.

#![allow(dead_code)]

pub mod authority;
pub mod datasets;
pub mod fpc;
pub mod order;
pub mod payments;
pub mod product;
pub mod shop;

use std::sync::{Arc, Mutex, PoisonError};

use app::http::auth;
use app::models::core::CoreConfig;
use app::models::product::ProductAttributeValue;
use app::models::user::{Admin, PermissionType, Role};
use app::support::{core, php, routes};
use laravel::db::Values;
use laravel::model::{Faker, create};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// `fake()`: draws from the application's factory faker, the generator the factories the benches
/// run share, so a seeded test stays repeatable.
pub fn fake<T: Send + 'static>(draw: impl FnOnce(&mut Faker) -> T + Send + 'static) -> T {
    let draw = Mutex::new(Some(draw));
    let drawn = Arc::new(Mutex::new(None));
    let slot = Arc::clone(&drawn);

    // The framework hands its faker only to factory states, which run as a factory builds its
    // create; the create itself is dropped unsent.
    drop(
        ProductAttributeValue::factory()
            .state(move |value, fake| {
                if let Some(draw) = draw.lock().unwrap_or_else(PoisonError::into_inner).take() {
                    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(draw(fake));
                }
                value
            })
            .create(),
    );

    let value = drawn.lock().unwrap_or_else(PoisonError::into_inner).take();
    value.expect("the factory runs its states as it builds")
}

/// `array_merge($defaults, $overrides)` for string-keyed arrays: the overrides replace the defaults
/// of the same key and add the rest.
pub fn merge(defaults: Value, overrides: Value) -> Value {
    let mut merged = match defaults {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    if let Value::Object(overrides) = overrides {
        merged.extend(overrides);
    }
    Value::Object(merged)
}

/// The columns of a PHP attributes array, for `update_values`: arrays and objects are stored as
/// JSON, the way the models cast them, and numbers go as text for the column's type to read, as
/// PDO's untyped PostgreSQL parameters do (`1` fills a boolean column).
pub fn json_values(attributes: &Value) -> Values {
    let mut values = Values::new();
    let Value::Object(attributes) = attributes else {
        return values;
    };

    for (column, value) in attributes {
        values = match value {
            Value::Null => values.set(column, None::<String>),
            Value::Bool(flag) => values.set(column, *flag),
            Value::Number(number) => values.set(column, number.to_string()),
            Value::String(text) => values.set(column, text.clone()),
            other => values.set(column, other.clone()),
        };
    }

    values
}

/// Whether a PHP attributes array is empty.
pub fn is_empty(attributes: &Value) -> bool {
    attributes.as_object().is_none_or(|attributes| attributes.is_empty())
}

/// `route($name)`, absolute.
pub fn route(name: &str) -> String {
    routes::url(name, vec![]).expect("the route is named")
}

/// `route($name, $parameters)`.
pub fn route_with(name: &str, params: Vec<routes::Param>) -> String {
    routes::url(name, params).expect("the route is named")
}

/// The fields a browser posts for `$data`: nested arrays flattened to PHP's `a[b][0]` keys,
/// `true`/`false` as `1`/`` and `null` as an empty field, the way Laravel's test client encodes them.
pub fn form_fields(data: Value) -> Vec<(String, String)> {
    fn flatten(prefix: String, value: &Value, fields: &mut Vec<(String, String)>) {
        match value {
            Value::Object(map) => {
                for (key, value) in map {
                    let name = if prefix.is_empty() {
                        key.clone()
                    } else {
                        format!("{prefix}[{key}]")
                    };
                    flatten(name, value, fields);
                }
            }
            Value::Array(items) => {
                for (index, value) in items.iter().enumerate() {
                    flatten(format!("{prefix}[{index}]"), value, fields);
                }
            }
            Value::Null => fields.push((prefix, String::new())),
            Value::Bool(flag) => fields.push((prefix, if *flag { "1".into() } else { String::new() })),
            Value::Number(number) => fields.push((prefix, number.to_string())),
            Value::String(text) => fields.push((prefix, text.clone())),
        }
    }

    let mut fields = Vec::new();
    flatten(String::new(), &data, &mut fields);
    fields
}

/// The session `actingAs($admin, 'admin')` gives a request.
pub fn admin_session(admin: &Admin) -> Value {
    json!({ auth::admin::SESSION_KEY: admin.id })
}

/// The session `actingAs($customer, 'customer')` gives a request.
pub fn customer_session(customer_id: u32) -> Value {
    json!({ auth::customer::SESSION_KEY: customer_id })
}

/// `loginAsAdmin()`: a new admin of the seeded Administrator role. Send its session with
/// `.with_session(admin_session(&admin))` on each request.
pub async fn login_as_admin() -> laravel::Result<Admin> {
    Admin::factory().create().await
}

/// Kept for the tests ported before `login_as_admin` was named after the bench method.
pub async fn admin() -> laravel::Result<Admin> {
    login_as_admin().await
}

/// `loginAsAdminWithPermissions($permissions)`: an admin of a new custom role holding only these.
pub async fn login_as_admin_with_permissions(permissions: &[&str]) -> laravel::Result<Admin> {
    let role = create!(Role::factory() {
        permission_type: PermissionType::Custom,
        permissions: Some(json!(permissions)),
    })
    .await?;

    create!(Admin::factory() { role_id: role.id }).await
}

/// `assertSeeText($text)`: the text appears in the response once its tags are stripped. An admin
/// screen is an Inertia page the browser renders: there the text is seen when the page's props
/// carry it or the screen's components render it (`screen_renders`).
pub fn assert_see_text(response: &TestResponse, text: &str) {
    let body = php::strip_tags(&response.text());
    let escaped = php_escape(text);
    if body.contains(&escaped) {
        return;
    }
    if let Some(page) = inertia_page(response) {
        let component = page["component"].as_str().unwrap_or_default().to_owned();
        assert!(
            screen_renders(&component, text),
            "expected the screen {component} to render the text [{text}]: neither its props nor its components' \
             translations or markup hold it"
        );
        return;
    }
    panic!("expected to see text [{text}] in the response:\n{body}");
}

/// The Inertia page object an admin response carries: the JSON of an `X-Inertia` visit, or the
/// `<script data-page="app">` of a full page load.
pub fn inertia_page(response: &TestResponse) -> Option<Value> {
    let text = response.text();
    if let Ok(page) = serde_json::from_str::<Value>(&text) {
        return page.get("component").is_some().then_some(page);
    }
    let start = text.find("<script data-page=\"app\" type=\"application/json\">")?;
    let json = &text[start..];
    let json = &json[json.find('>')? + 1..];
    let json = &json[..json.find("</script>")?];
    serde_json::from_str(json).ok()
}

/// `assertInertia(fn ($page) => $page->component($component))`.
pub fn assert_inertia_component(response: &TestResponse, component: &str) {
    let page = inertia_page(response).expect("expected an Inertia page response");
    assert_eq!(
        page["component"],
        json!(component),
        "the response renders another screen"
    );
}

/// Whether the screen `component` (`Admin/Settings/Roles/Index`) renders `text`: a translation
/// one of its components looks up reads `text` (with any `:placeholder` filled in), or `text`
/// is written in one of their templates. Its components are the page's `.vue` file and every
/// `.vue` file it imports, transitively, from the panel's sources.
pub fn screen_renders(component: &str, text: &str) -> bool {
    use std::sync::LazyLock;

    static KEY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"['"`]([a-z_-]+::[A-Za-z0-9_.-]+)['"`]"#).expect("valid"));
    static PLACEHOLDER: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r":[A-Za-z_]+").expect("valid"));

    let wanted = text.trim();
    screen_sources(component).iter().any(|source| {
        source.contains(wanted)
            || KEY.captures_iter(source).any(|key| {
                let line = app::support::translator::trans(&key[1], &[]);
                if line == key[1] {
                    return false;
                }
                if line.contains(wanted) {
                    return true;
                }
                let pattern = PLACEHOLDER
                    .split(&line)
                    .map(regex::escape)
                    .collect::<Vec<_>>()
                    .join(".+?");
                regex::Regex::new(&format!("^{pattern}$")).is_ok_and(|pattern| pattern.is_match(wanted))
            })
    })
}

/// The sources of the screen `component`'s `.vue` files: the page's, and every `.vue` file it
/// imports, transitively, from the panel's sources, with the partials an `$include()` of a
/// computed name may load (`admin/screens/**/Partial.vue`) when the page uses one.
pub fn screen_sources(component: &str) -> Vec<String> {
    use std::collections::BTreeSet;
    use std::sync::LazyLock;

    static IMPORT: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?:from|import)\s*\(?\s*['"]((?:\.{1,2}/|@admin/)[^'"]+\.vue)['"]"#).expect("valid")
    });

    static TAG: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"<([A-Z][A-Za-z]+|v-[a-z][a-z-]*)[\s/>]").expect("valid"));

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/js");
    let mut queue = vec![root.join("pages").join(format!("{component}.vue"))];
    let mut seen = BTreeSet::new();
    let mut sources = Vec::new();
    while let Some(file) = queue.pop() {
        let Ok(file) = file.canonicalize() else { continue };
        if !seen.insert(file.clone()) {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        for import in IMPORT.captures_iter(&source) {
            let path = &import[1];
            queue.push(match path.strip_prefix("@admin/") {
                Some(rest) => root.join("admin").join(rest),
                None => file.parent().map_or_else(Default::default, |dir| dir.join(path)),
            });
        }
        if source.contains("$include(") {
            queue.extend(partials(&root.join("admin/screens")));
        }
        // The components every screen uses without importing them (`components/index.ts`).
        for tag in TAG.captures_iter(&source) {
            let tag = &tag[1];
            let components = root.join("admin/components");
            if let Some(kebab) = tag.strip_prefix("v-") {
                let name: String = std::iter::once("V".to_owned())
                    .chain(kebab.split('-').map(|word| {
                        let mut chars = word.chars();
                        chars
                            .next()
                            .map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
                    }))
                    .collect();
                queue.extend(files_named(&components.join("internal"), &format!("{name}.vue")));
            } else {
                queue.push(components.join("blade").join(format!("{tag}.vue")));
                queue.push(components.join("page").join(format!("{tag}.vue")));
            }
        }
        sources.push(source);
    }
    sources
}

fn partials(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    files_named(dir, "Partial.vue")
}

fn files_named(dir: &std::path::Path, file: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_named(&path, file));
        } else if path.file_name().is_some_and(|name| name == file) {
            found.push(path);
        }
    }
    found
}

/// The screen `component`'s components hold `snippet` in their source: what an assertion on the
/// markup Blade rendered checks of a screen the browser renders.
pub fn assert_screen_source_contains(component: &str, snippet: &str) {
    assert!(
        screen_sources(component).iter().any(|source| source.contains(snippet)),
        "expected the components of {component} to contain `{snippet}`"
    );
}

/// What an admin screen shows, for the assertions Blade's HTML answered (`assertSee`,
/// `assertSeeHtml`, `assertDontSee`): the response's text, its page object as plain JSON (no
/// `\/` escapes), and, for markup and translations, the screen's components.
pub trait ScreenAssertions {
    /// `assertSee($text)` / `assertSeeHtml($html)` of a screen: the response or its page's data
    /// hold `text`, or the screen's components write it or a translation reading it.
    fn assert_screen_shows(&self, text: &str) -> &Self;
    /// `assertDontSee($text)` of a screen: neither its data nor its components hold `text`.
    fn assert_screen_hides(&self, text: &str) -> &Self;
}

impl ScreenAssertions for TestResponse {
    fn assert_screen_shows(&self, text: &str) -> &Self {
        if page_text(self).contains(text) {
            return self;
        }
        let page = inertia_page(self).unwrap_or_else(|| panic!("expected to see [{text}] in the response"));
        let component = page["component"].as_str().unwrap_or_default();
        assert!(
            screen_renders(component, text),
            "expected the screen {component} to show [{text}]: neither its data nor its components hold it"
        );
        self
    }

    fn assert_screen_hides(&self, text: &str) -> &Self {
        assert!(
            !page_text(self).contains(text),
            "expected the response not to hold [{text}]"
        );
        if let Some(page) = inertia_page(self) {
            let component = page["component"].as_str().unwrap_or_default();
            assert!(
                !screen_sources(component).iter().any(|source| source.contains(text)),
                "expected the components of {component} not to hold [{text}]"
            );
        }
        self
    }
}

/// The response's text, with its page object (when it is one) as plain JSON after it: what
/// `str::contains` checks of a screen's data.
pub fn page_text(response: &TestResponse) -> String {
    let mut text = response.text();
    if let Some(page) = inertia_page(response) {
        text.push('\n');
        text.push_str(&page.to_string());
    }
    text
}

/// Every value held under `key` anywhere in `value`, depth first.
pub fn values_under(value: &Value, key: &str) -> Vec<Value> {
    let mut found = Vec::new();
    match value {
        Value::Object(map) => {
            for (name, child) in map {
                if name == key {
                    found.push(child.clone());
                }
                found.extend(values_under(child, key));
            }
        }
        Value::Array(items) => items.iter().for_each(|child| found.extend(values_under(child, key))),
        _ => {}
    }
    found
}

/// The screen's page `.vue` file holds `snippets` in this order.
pub fn assert_screen_source_in_order(component: &str, snippets: &[&str]) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("resources/js/pages/{component}.vue"));
    let source = std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("the screen {component} exists"));
    let mut at = 0;
    for snippet in snippets {
        let found = source[at..]
            .find(snippet)
            .unwrap_or_else(|| panic!("expected {component} to hold {snippets:?} in order, missing `{snippet}`"));
        at += found + snippet.len();
    }
}

/// The props of an Inertia page response, as a JSON string: where the data the screen renders is.
pub fn page_props(response: &TestResponse) -> Value {
    inertia_page(response).expect("expected an Inertia page response")["props"].clone()
}

/// `assertDontSeeText($text)`.
pub fn assert_dont_see_text(response: &TestResponse, text: &str) {
    let body = php::strip_tags(&response.text());
    let escaped = php_escape(text);
    assert!(
        !body.contains(&escaped),
        "expected not to see text [{text}] in the response:\n{body}"
    );
}

fn php_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// `assertAuthenticatedAs($admin, 'admin')`.
pub fn assert_admin_authenticated_as(response: &TestResponse, admin: &Admin) {
    response.assert_session_has(auth::admin::SESSION_KEY, admin.id);
}

/// `assertGuest('admin')`.
pub fn assert_admin_guest(response: &TestResponse) {
    response.assert_session_missing(auth::admin::SESSION_KEY);
}

/// `assertAuthenticatedAs($customer, 'customer')`.
pub fn assert_customer_authenticated_as(response: &TestResponse, customer_id: u32) {
    response.assert_session_has(auth::customer::SESSION_KEY, customer_id);
}

/// `assertGuest('customer')`.
pub fn assert_customer_guest(response: &TestResponse) {
    response.assert_session_missing(auth::customer::SESSION_KEY);
}

/// `assertModelWise([Model::class => [[...], ...]])`: each row is present in its table.
pub async fn assert_model_wise(app: &Application, rows: &[(&str, Value)]) {
    for (table, row) in rows {
        app.assert_database_has(table, row.clone()).await;
    }
}

/// `expect($actual)->toBePrice($expected, $decimal)`: equal once both are formatted to the current
/// currency's decimals, a difference under half its smallest unit counting as none.
pub fn assert_price(expected: f64, actual: f64, decimal: Option<usize>) {
    let decimal = decimal.unwrap_or_else(|| {
        core::try_current()
            .and_then(|core| core.current_currency().map(|currency| currency.decimal as usize))
            .unwrap_or(2)
    });
    let actual = if (actual - expected).abs() <= 0.5 / 10f64.powi(decimal as i32) {
        expected
    } else {
        actual
    };
    assert_eq!(
        php::number_format(actual, decimal, ".", ","),
        php::number_format(expected, decimal, ".", ","),
        "expected price {expected}, got {actual}"
    );
}

/// `setConfig($code, $value)`: store a setting for the current channel and locale.
pub async fn set_config(settings: &[(&str, Value)]) -> laravel::Result<()> {
    let core = core::load().await?;
    let channel = core.current_channel_code().unwrap_or("default").to_owned();
    let locale = core
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_else(|| "en".into());

    for (code, value) in settings {
        CoreConfig::query().filter(CoreConfig::code.eq(*code)).delete().await?;
        let value = match value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            Value::Bool(flag) => {
                if *flag {
                    "1".into()
                } else {
                    String::new()
                }
            }
            other => other.to_string(),
        };
        create!(CoreConfig {
            code: *code,
            value: value,
            channel_code: Some(channel.clone()),
            locale_code: Some(locale.clone()),
        })
        .await?;
    }

    core::refresh().await?;
    Ok(())
}
