//! Port of `Webkul\Admin\Http\Controllers\ConfigurationController`: the system configuration's
//! sections, the fields of one of them, saving them, and the files they hold; with the cache,
//! storage sync and search engine actions its pages offer.

pub mod cache_management;
mod form;
pub mod search_engines;
pub mod storage_sync;

use laravel::prelude::*;
use laravel::storage;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::admin::configuration;
use crate::admin::system_information;
use crate::models::core::CoreConfig;
use crate::product::search::{SearchEngine, connection};
use crate::support::core::config::is_truthy;
use crate::support::core::filesystem::SupportedFilesystem;
use crate::support::core::system_config::{Item, OptionSources, SystemConfig};
use crate::support::core::{self, Core};
use crate::support::translator::trans;
use crate::support::views::system_config::OPTION_SOURCES;

/// `{slug?}/{slug2?}`: the configuration section and its group.
#[derive(Deserialize)]
pub struct Slugs {
    slug: Option<String>,
    slug2: Option<String>,
}

/// `request()->all()`: the query string and the body, the body's values over the query's.
fn input(core: &Core) -> Value {
    let request = core.request();

    let mut input = request.query.clone();
    input.extend(request.input.clone());

    Value::Object(input)
}

/// `admin.configuration.index`: every section, or the fields of the group `slug2` of `slug`.
pub async fn index(Params(slugs): Params<Slugs>) -> laravel::Result<Response> {
    let core = core::current();

    let sources = OptionSources::load().await?;

    core.set_view_data(OPTION_SOURCES, serde_json::to_value(&sources)?);

    let slug = slugs.slug.filter(|slug| !slug.is_empty());
    let slug2 = slugs.slug2.filter(|slug2| !slug2.is_empty());

    let config = SystemConfig::build(&sources);

    let (Some(slug), Some(slug2)) = (slug, slug2) else {
        let items: Vec<Value> = config.items().iter().map(|item| item.to_panel(false)).collect();
        return Ok(crate::admin_ui::page(
            "admin.configuration.index",
            json!({ "systemConfig": { "items": items } }),
        )
        .into_response());
    };

    let item = config
        .active_item(Some(&slug), Some(&slug2))
        .ok_or_else(|| laravel::abort(404))?;

    core.load_countries().await?;

    Ok(crate::admin_ui::page("admin.configuration.edit", edit_data(&core, item).await?).into_response())
}

/// What the custom views among the item's fields read, which they can't load themselves.
async fn edit_data(core: &Core, item: &Item) -> laravel::Result<Value> {
    let mut data = Map::new();

    // What `system_config()` answered the views: the item, and each field's stored value in the
    // requested channel and locale (`getConfigData($field->getNameKey(), ...)`).
    let channel = core.requested_channel_code();
    let locale = core.requested_locale_code();
    let values: Map<String, Value> = item
        .children
        .iter()
        .flat_map(Item::fields)
        .map(|field| {
            let key = field.name_key();
            let value = core.config_data_in(&key, channel.as_deref(), Some(&locale));
            (key, value)
        })
        .collect();
    data.insert(
        "systemConfig".to_owned(),
        json!({ "active": item.to_panel(true), "values": values }),
    );

    let blade_fields: Vec<(String, String)> = item
        .children
        .iter()
        .flat_map(|child| {
            child
                .fields()
                .into_iter()
                .filter(|field| field.r#type == "blade")
                .filter_map(|field| field.path.map(|path| (child.key.clone(), path)))
                .collect::<Vec<_>>()
        })
        .collect();

    let uses = |view: &str| blade_fields.iter().any(|(_, path)| path == view);

    if uses("admin::configuration.custom-views.about") {
        data.insert("aboutColumns".to_owned(), about_columns().await?);
    }

    let mut verdicts = Map::new();

    for (key, path) in &blade_fields {
        if path != "admin::configuration.custom-views.search-engine-connection" {
            continue;
        }

        let Some(engine) = key.split('.').nth(1).and_then(SearchEngine::try_from_value) else {
            continue;
        };

        verdicts.insert(
            key.clone(),
            json!({
                "value": engine.value(),
                "verdict": connection::cached(engine).await?,
            }),
        );
    }

    data.insert("searchEngines".to_owned(), Value::Object(verdicts));

    let driver = SupportedFilesystem::current_driver();

    let chosen = SupportedFilesystem::from_config(&crate::support::core::config::display(
        &core.config_data(SupportedFilesystem::CONFIG_KEY),
    ));

    data.insert(
        "storageSync".to_owned(),
        json!({
            "driverSupportsSync": driver.supports_sync(),
            "chosenSupportsSync": chosen.supports_sync(),
            "isIncomplete": chosen != driver && chosen.supports_sync(),
            "chosenTitle": format!(
                "admin::app.configuration.index.file-management.general.settings.drivers.{}",
                match chosen {
                    SupportedFilesystem::Local => "local",
                    SupportedFilesystem::S3 => "s3",
                    SupportedFilesystem::R2 => "r2",
                }
            ),
        }),
    );

    Ok(Value::Object(data))
}

/// `SystemInformation::columns()`, each value as the about page reads it (`$readable`).
async fn about_columns() -> laravel::Result<Value> {
    let flag = |value: bool| {
        trans(
            &format!(
                "admin::app.configuration.index.about.general.values.{}",
                if value { "yes" } else { "no" }
            ),
            &[],
        )
    };

    let readable = |value: &Value| match value {
        Value::Bool(value) => flag(*value),
        Value::Array(entries) => entries
            .iter()
            .map(|entry| match entry {
                Value::Bool(entry) => flag(*entry),
                other => crate::support::core::config::display(other),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Value::Null => trans(
            "admin::app.configuration.index.about.general.values.not-configured",
            &[],
        ),
        Value::String(text) if text.is_empty() || text == "null" => trans(
            "admin::app.configuration.index.about.general.values.not-configured",
            &[],
        ),
        other => crate::support::core::config::display(other),
    };

    let mut columns = serde_json::to_value(system_information::columns().await?)?;

    for card in columns
        .as_array_mut()
        .into_iter()
        .flatten()
        .flat_map(|column| column.as_array_mut().into_iter().flatten())
    {
        if let Some(Value::Object(entries)) = card.get_mut("entries") {
            for value in entries.values_mut() {
                *value = Value::String(readable(value));
            }
        }
    }

    Ok(columns)
}

/// `admin.configuration.search`: the sections and fields whose title holds the `query`.
pub async fn search() -> laravel::Result<Json<Value>> {
    let core = core::current();

    let Some(Value::String(term)) = core
        .request()
        .query
        .get("query")
        .filter(|term| term.as_str() != Some(""))
    else {
        return Err(laravel::abort(404));
    };

    let config = SystemConfig::load().await?;

    Ok(Json(json!({
        "data": configuration::search(config.items(), term)?,
    })))
}

/// `admin.configuration.store`: the submitted fields saved, unless the form would disable every
/// carrier or every payment method.
pub async fn store(session: Session, request: Request) -> laravel::Result<Response> {
    let core = core::current();

    let input = input(&core);

    let uploads = form::uploads(request).await?;

    form::validate(&input, &uploads).await?;

    if let Some(carriers) = input.pointer("/sales/carriers").filter(|carriers| !carriers.is_null()) {
        if !any_active(carriers) {
            session.flash(
                "error",
                trans("admin::app.configuration.index.enable-at-least-one-shipping", &[]),
            );

            return Ok(Redirect::back().into_response());
        }
    } else if let Some(methods) = input
        .pointer("/sales/payment_methods")
        .filter(|methods| !methods.is_null())
        && switches_off_every_payment_method(&core, methods)
    {
        session.flash(
            "error",
            trans("admin::app.configuration.index.enable-at-least-one-payment", &[]),
        );

        return Ok(Redirect::back().into_response());
    }

    let mut data = input;

    if let Value::Object(fields) = &mut data {
        fields.remove("_token");
        fields.remove("admin_locale");
    }

    // `request()->all()` holds the uploads among the fields, so each one is saved under its field.
    for code in uploads.keys() {
        place_upload(&mut data, code);
    }

    configuration::save_with_uploads(data, &uploads).await?;

    session.flash("success", trans("admin::app.configuration.index.save-message", &[]));

    Ok(Redirect::back().into_response())
}

/// The field of an upload in the form's data, where the input of a multipart form lacks it.
fn place_upload(data: &mut Value, code: &str) {
    let mut node = data;

    for segment in code.split('.') {
        let Value::Object(fields) = node else {
            return;
        };

        node = fields.entry(segment.to_owned()).or_insert_with(|| json!({}));
    }

    if node.as_object().is_some_and(serde_json::Map::is_empty) {
        *node = Value::String(String::new());
    }
}

/// Whether one of the carriers (or payment methods) is `active`.
fn any_active(entries: &Value) -> bool {
    let entries: Vec<&Value> = match entries {
        Value::Object(map) => map.values().collect(),
        Value::Array(items) => items.iter().collect(),
        _ => Vec::new(),
    };

    entries.into_iter().any(|entry| is_truthy(&entry["active"]))
}

/// Whether the payment form switches off the store's last active method: a method a package
/// registers is active now, and none would be once the form is saved. Without an active method (no
/// payment package installed, or every one already off) nothing is switched off and the form
/// saves: the check never keeps settings from being saved. A method whose package declares no
/// `active` setting counts as on.
fn switches_off_every_payment_method(core: &Core, submitted: &Value) -> bool {
    let codes: Vec<String> = crate::payment::gateways::all()
        .iter()
        .map(|gateway| gateway.code().to_owned())
        .collect();

    let active_now = |code: &str| {
        let active = core.config_data(&format!("sales.payment_methods.{code}.active"));
        active.is_null() || is_truthy(&active)
    };
    let active_after = |code: &str| match submitted.get(code).and_then(|method| method.get("active")) {
        Some(active) => is_truthy(active),
        None => active_now(code),
    };

    codes.iter().any(|code| active_now(code)) && !codes.iter().any(|code| active_after(code))
}

/// `admin.configuration.download`: a file uploaded through a configuration field.
pub async fn download(Params((_, _, path)): Params<(String, String, String)>) -> laravel::Result<Response> {
    let config = CoreConfig::query()
        .filter(CoreConfig::value.eq(format!("configurations/{path}")))
        .first()
        .await?;

    let Some(config) = config else {
        return Err(laravel::abort(404));
    };

    if !storage::exists(&config.value).await? {
        return Err(laravel::abort(404));
    }

    Ok(storage::download(&config.value)?.into_response())
}
