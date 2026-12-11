//! Port of `Webkul\Admin\Http\Requests\ConfigurationForm`: the rules of every configuration
//! section the request submits a field of, read from `config('core')` rather than from anything
//! the request describes, and the files the form uploads.

use std::collections::BTreeMap;

use laravel::http::UploadedFile;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::admin::configuration::ConfigUploads;
use crate::http::validation::{self, file_matches_mimes};
use crate::support::core::config;
use crate::support::core::depends_condition::DependsCondition;
use crate::support::core::sanitizer::mime_type;
use crate::support::translator::trans;

/// `$request->has($key)`: the input holds the key, or a file was uploaded under it.
fn has(input: &Value, uploads: &ConfigUploads, key: &str) -> bool {
    validation::get(input, key).is_some() || uploads.contains_key(key)
}

/// The configuration sections of `config('core')` with fields.
fn sections() -> Vec<(&'static str, &'static Vec<Value>)> {
    let Some(Value::Array(items)) = config::get("core") else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| match (item["key"].as_str(), item.get("fields")) {
            (Some(key), Some(Value::Array(fields))) => Some((key, fields)),
            _ => None,
        })
        .collect()
}

/// `submitsFieldOf($item)`.
fn submits_field_of(input: &Value, uploads: &ConfigUploads, key: &str, fields: &[Value]) -> bool {
    fields
        .iter()
        .any(|field| has(input, uploads, &format!("{key}.{}", text(&field["name"]))))
}

fn text(value: &Value) -> String {
    config::display(value)
}

/// Attributes paired with their rules, or with the names their messages call them by.
type ByAttribute = Vec<(String, String)>;

/// `rules()` and `attributes()`: each submitted section's fields with their rules, and the
/// names their messages call them by.
fn rules(input: &Value, uploads: &ConfigUploads) -> (ByAttribute, ByAttribute) {
    let mut rules: ByAttribute = Vec::new();
    let mut attributes = Vec::new();

    for (key, fields) in sections() {
        if !submits_field_of(input, uploads, key, fields) {
            continue;
        }

        for field in fields {
            let name = format!("{key}.{}", text(&field["name"]));

            attributes.push((name.clone(), trans(&text(&field["title"]), &[])));

            if has(input, uploads, &format!("{name}.delete")) {
                continue;
            }

            let condition = DependsCondition::new(field["depends"].as_str());

            let sibling = format!("{key}.{}", condition.field_name());

            if !condition.permits(has(input, uploads, &sibling), validation::get(input, &sibling)) {
                continue;
            }

            let validation = match &field["validation"] {
                Value::Null => "nullable".to_owned(),
                other => text(other),
            };

            let mut field_rules: Vec<String> = validation.split('|').map(custom_rule).collect();

            field_rules.extend(type_rules(field["type"].as_str()).iter().map(|rule| (*rule).to_owned()));

            rules.push((name, field_rules.join("|")));
        }
    }

    (rules, attributes)
}

/// `getValidationRules`: Bagisto's rule objects under the names the validator knows them by.
fn custom_rule(rule: &str) -> String {
    match rule {
        "decimal" => "core_decimal".to_owned(),
        "phone" => "phone_number".to_owned(),
        other => other.to_owned(),
    }
}

/// `getTypeRules`: what a field's type implies, so a number can't be saved as a word.
fn type_rules(r#type: Option<&str>) -> &'static [&'static str] {
    match r#type {
        Some("boolean") => &["in:0,1"],
        Some("number") => &["numeric"],
        _ => &[],
    }
}

/// Validates the request as `ConfigurationForm` does, failing with its errors.
pub async fn validate(input: &Value, uploads: &ConfigUploads) -> laravel::Result<()> {
    let (rules, attributes) = rules(input, uploads);

    let attributes: Vec<(&str, String)> = attributes
        .iter()
        .map(|(name, display)| (name.as_str(), display.clone()))
        .collect();

    // An uploaded file isn't part of the input the rules read, so its own rules are checked on
    // the file.
    let input_rules: Vec<(&str, &str)> = rules
        .iter()
        .filter(|(name, _)| !uploads.contains_key(name))
        .map(|(name, rules)| (name.as_str(), rules.as_str()))
        .collect();

    let mut errors = validation::check_named(input, &input_rules, &[], &attributes).await?;

    for (name, rules) in &rules {
        let Some(file) = uploads.get(name) else {
            continue;
        };

        let display = attributes
            .iter()
            .find(|(attribute, _)| attribute == name)
            .map_or_else(|| name.replace('_', " "), |(_, display)| display.clone());

        if let Some(message) = check_file(file, rules, &display).await? {
            errors.add(name.clone(), message);
        }
    }

    if errors.is_empty() {
        return Ok(());
    }

    Err(errors.into())
}

/// `mimes` and `max` (in kilobytes) of an uploaded file.
async fn check_file(file: &UploadedFile, rules: &str, display: &str) -> laravel::Result<Option<String>> {
    for rule in rules.split('|') {
        let (name, parameters) = rule.split_once(':').unwrap_or((rule, ""));

        match name {
            "mimes" => {
                let extensions: Vec<&str> = parameters.split(',').collect();

                let is_svg = extensions.contains(&"svg") && mime_type(&file.bytes().await?).contains("svg");

                if !is_svg && !file_matches_mimes(&extensions, file).await? {
                    return Ok(Some(trans(
                        "validation.mimes",
                        &[("attribute", display), ("values", &extensions.join(", "))],
                    )));
                }
            }
            "max" => {
                let max: f64 = parameters.parse().unwrap_or_default();

                if file.size() as f64 / 1024.0 > max {
                    return Ok(Some(trans(
                        "validation.max.file",
                        &[("attribute", display), ("max", parameters)],
                    )));
                }
            }
            _ => {}
        }
    }

    Ok(None)
}

/// A file a configuration field takes: its upload, when one was chosen.
#[derive(Deserialize, laravel::validation::Validate)]
struct AdminLogoFiles {
    logo_image: Option<UploadedFile>,
    favicon: Option<UploadedFile>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct DesignFiles {
    admin_logo: Option<AdminLogoFiles>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct GeneralFiles {
    design: Option<DesignFiles>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct ImageFile {
    image: Option<UploadedFile>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct PrintOutFiles {
    logo: Option<UploadedFile>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct InvoiceSettingsFiles {
    pdf_print_outs: Option<PrintOutFiles>,
}

#[derive(Deserialize, laravel::validation::Validate)]
struct SalesFiles {
    payment_methods: Option<BTreeMap<String, ImageFile>>,
    invoice_settings: Option<InvoiceSettingsFiles>,
}

/// The image fields of `config('core')`: a typed input's fields are fixed, so the fields that take
/// a file are named one by one.
#[laravel::input]
#[validate(anyone)]
struct ConfigurationFiles {
    general: Option<GeneralFiles>,
    sales: Option<SalesFiles>,
}

/// `request()->file($fieldName)` for every field of the form: the files a multipart form
/// uploads, by the code of their field.
pub async fn uploads(mut request: Request) -> laravel::Result<ConfigUploads> {
    let multipart = request
        .header("content-type")
        .is_some_and(|content_type| content_type.starts_with("multipart/form-data"));

    if !multipart {
        return Ok(ConfigUploads::new());
    }

    // Only the objects leading to a file field are kept, so the values posted beside the files
    // don't have to decode as one.
    request.transform_input(|input| {
        let original = Value::Object(std::mem::take(input));
        let mut skeleton = Value::Object(Map::new());

        for code in ["general.design.admin_logo", "sales.invoice_settings.pdf_print_outs"] {
            keep_path(&original, &mut skeleton, code);
        }

        if let Some(Value::Object(methods)) = validation::get(&original, "sales.payment_methods") {
            for method in methods.keys() {
                keep_path(&original, &mut skeleton, &format!("sales.payment_methods.{method}"));
            }
        }

        if let Value::Object(skeleton) = skeleton {
            *input = skeleton;
        }
    });

    let files = request.validate::<ConfigurationFiles>().await?;

    let mut uploads = ConfigUploads::new();

    let mut insert = |code: String, file: Option<UploadedFile>| {
        if let Some(file) = file {
            uploads.insert(code, file);
        }
    };

    if let Some(logo) = files
        .general
        .and_then(|general| general.design)
        .and_then(|design| design.admin_logo)
    {
        insert("general.design.admin_logo.logo_image".to_owned(), logo.logo_image);
        insert("general.design.admin_logo.favicon".to_owned(), logo.favicon);
    }

    if let Some(sales) = files.sales {
        for (method, files) in sales.payment_methods.unwrap_or_default() {
            insert(format!("sales.payment_methods.{method}.image"), files.image);
        }

        if let Some(print_outs) = sales.invoice_settings.and_then(|settings| settings.pdf_print_outs) {
            insert("sales.invoice_settings.pdf_print_outs.logo".to_owned(), print_outs.logo);
        }
    }

    Ok(uploads)
}

/// Copies the objects along `code` from `source` into `target` as empty objects, when the source
/// holds them.
fn keep_path(source: &Value, target: &mut Value, code: &str) {
    let mut source = source;
    let mut target = target;

    for segment in code.split('.') {
        let Some(next) = source.get(segment).filter(|next| next.is_object()) else {
            return;
        };

        source = next;

        let Value::Object(map) = target else {
            return;
        };

        target = map.entry(segment.to_owned()).or_insert_with(|| json!({}));
    }
}
