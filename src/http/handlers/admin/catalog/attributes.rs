//! Port of `Webkul\Admin\Http\Controllers\Catalog\AttributeController`.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::http::UploadedFile;
use laravel::http::client::Attachment;
use laravel::prelude::*;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, Validate, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use super::{MassDestroyRequest, request_all, request_boolean, request_has};
use crate::admin::data_grids::catalog::attributes::AttributeDataGrid;
use crate::attribute::attribute_options::SwatchValue;
use crate::attribute::attributes;
use crate::events::{
    AttributeCreated, AttributeCreating, AttributeDeleted, AttributeDeleting, AttributeUpdated, AttributeUpdating,
};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::validation::{Image, Mimes};
use crate::models::attribute::{Attribute, AttributeOption};
use crate::support::core::media_file_name;
use crate::support::core::rules::{Code, Regex};
use crate::support::translator::trans;
use crate::support::{core, routes, storage};

/// `AttributeController::BOOLEAN_FIELDS`: the form's checkboxes, `false` when left unticked.
const BOOLEAN_FIELDS: [&str; 9] = [
    "is_required",
    "is_unique",
    "is_filterable",
    "is_configurable",
    "is_visible_on_front",
    "is_comparable",
    "value_per_locale",
    "value_per_channel",
    "enable_wysiwyg",
];

/// `AttributeTypeEnum::getValues()`.
const ATTRIBUTE_TYPES: [&str; 11] = [
    "text",
    "textarea",
    "price",
    "boolean",
    "checkbox",
    "select",
    "multiselect",
    "date",
    "datetime",
    "image",
    "file",
];

/// `SwatchTypeEnum::getValues()`.
const SWATCH_TYPES: [&str; 4] = ["dropdown", "color", "image", "text"];

/// `ValidationEnum::getValues()`.
const VALIDATIONS: [&str; 5] = ["numeric", "email", "decimal", "url", "regex"];

/// The swatch images an attribute form uploads, by option key, collected as their rules check
/// them.
#[laravel::once]
async fn swatch_uploads() -> Arc<Mutex<Vec<(String, UploadedFile)>>> {
    Arc::new(Mutex::new(Vec::new()))
}

/// `swatchValueRules()` for `options.*.swatch_value`: an uploaded swatch must be an image of the
/// allowed types; any other value passes. The messages name it as the form (`create` or `edit`)
/// labels it.
struct SwatchValueRule(&'static str);

impl ValidationRule for SwatchValueRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(file) = field.value.and_then(InputValue::as_file) else {
            return Ok(());
        };

        let label = trans(&format!("admin::app.catalog.attributes.{}.option.image", self.0), &[]);
        let mimes = Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]);

        if !Image::matches(file).await? {
            return Err(RuleError::invalid(trans("validation.image", &[("attribute", &label)])));
        }

        if !mimes.matches(file).await? {
            return Err(RuleError::invalid(trans(
                "validation.mimes",
                &[("attribute", &label), ("values", &mimes.0.join(", "))],
            )));
        }

        let key = field
            .name
            .strip_prefix("options.")
            .and_then(|name| name.strip_suffix(".swatch_value"))
            .unwrap_or_default()
            .to_owned();

        swatch_uploads()
            .await
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((key, file.clone()));

        Ok(())
    }
}

/// The rules of each `options.*` entry of the create form.
#[derive(Validate)]
struct CreateOptionRules {
    #[validate(SwatchValueRule("create"))]
    swatch_value: Option<Value>,
    #[validate(max_length(255))]
    swatch_alt: Option<Value>,
    #[validate(max_length(150))]
    swatch_file_name: Option<Value>,
}

/// The rules of each `options.*` entry of the edit form.
#[derive(Validate)]
struct EditOptionRules {
    #[validate(SwatchValueRule("edit"))]
    swatch_value: Option<Value>,
    #[validate(max_length(255))]
    swatch_alt: Option<Value>,
    #[validate(max_length(150))]
    swatch_file_name: Option<Value>,
}

/// `options.*` over the option keys the form sends (`option_0`, or an option's id), or over a
/// JSON list's indexes. A form whose options only carry uploads has none in the non-file input.
fn keyed_options(rules: Rules) -> Rules {
    if core::current()
        .request()
        .input
        .get("options")
        .is_some_and(Value::is_array)
    {
        rules
    } else {
        rules.keyed("options")
    }
}

/// The `regex` rules `store` and `update` share.
fn regex_rules(rules: Rules) -> Rules {
    rules.field("regex", (Rule::required_if("validation", "regex"), Rule::custom(Regex)))
}

/// `store`'s rules.
#[laravel::input]
pub struct StoreAttribute {
    #[validate(
        required,
        max_length(255),
        not_one_of(["type", "attribute_family_id"]),
        unique(Attribute::code),
        Code
    )]
    code: Option<String>,
    #[validate(required, max_length(255))]
    admin_name: Option<Value>,
    #[validate(required)]
    r#type: Option<Value>,
    validation: Option<Value>,
    regex: Option<Value>,
    default_value: Option<Value>,
}

impl ValidatesRequest for StoreAttribute {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let rules = keyed_options(rules.each::<CreateOptionRules>("options"));

        Ok(boolean_default_value(regex_rules(rules), self.r#type.as_ref()))
    }
}

/// `update`'s rules.
#[laravel::input]
pub struct UpdateAttribute {
    #[validate(required, max_length(255), Code)]
    code: Option<String>,
    #[validate(required, max_length(255))]
    admin_name: Option<Value>,
    #[validate(required)]
    r#type: Option<Value>,
    validation: Option<Value>,
    regex: Option<Value>,
    default_value: Option<Value>,
}

impl ValidatesRequest for UpdateAttribute {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok())
            .unwrap_or_default();

        let rules = rules
            .field("code", [Rule::unique(Attribute::code).ignore(id)])
            .each::<EditOptionRules>("options");
        let rules = keyed_options(rules);

        Ok(boolean_default_value(regex_rules(rules), self.r#type.as_ref()))
    }
}

/// `$rules['default_value'] = 'in:0,1'` for a boolean attribute.
fn boolean_default_value(rules: Rules, r#type: Option<&Value>) -> Rules {
    if r#type.and_then(Value::as_str) == Some("boolean") {
        rules.field("default_value", [Rule::one_of(["0", "1"])])
    } else {
        rules
    }
}

/// `admin.catalog.attributes.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(AttributeDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.catalog.attributes.index", ()).into_response())
}

/// The data the create and edit forms share.
fn form_data() -> Map<String, Value> {
    let core = core::current();

    let mut data = Map::new();
    data.insert("locales".to_owned(), json!(core.all_locales()));
    data.insert("attributeTypes".to_owned(), json!(ATTRIBUTE_TYPES));
    data.insert("swatchTypes".to_owned(), json!(SWATCH_TYPES));
    data.insert("validations".to_owned(), json!(VALIDATIONS));
    data
}

/// `admin.catalog.attributes.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.catalog.attributes.create", form_data()).into_response())
}

/// `request()->all()` with the form's booleans read as `request()->boolean()` and
/// `default_value` defaulting to null; `update` leaves out `is_unique`, `value_per_locale` and
/// `value_per_channel` when the form does not send them.
fn request_data(updating: bool) -> Map<String, Value> {
    let mut data = request_all();

    data.entry("default_value").or_insert(Value::Null);

    for field in BOOLEAN_FIELDS {
        if updating && ["is_unique", "value_per_locale", "value_per_channel"].contains(&field) && !request_has(field) {
            data.remove(field);

            continue;
        }

        data.insert(field.to_owned(), Value::Bool(request_boolean(field)));
    }

    data
}

/// The uploaded swatch images, handed to the option they belong to.
async fn attach_swatch_uploads(data: &mut Map<String, Value>) -> laravel::Result<Vec<(String, SwatchValue)>> {
    let uploads = std::mem::take(&mut *swatch_uploads().await.lock().unwrap_or_else(PoisonError::into_inner));

    let mut attached = Vec::new();

    for (key, file) in uploads {
        let attachment = Attachment::from_data(file.bytes().await?, file.client_name().to_owned());

        if let Some(Value::Object(options)) = data.get_mut("options")
            && let Some(Value::Object(option)) = options.get_mut(&key)
        {
            option.remove("swatch_value");
        }

        attached.push((key, SwatchValue::Upload(attachment)));
    }

    Ok(attached)
}

/// `admin.catalog.attributes.store`.
pub async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    request.validate::<StoreAttribute>().await?;

    let mut data = request_data(false);
    let uploads = attach_swatch_uploads(&mut data).await?;

    AttributeCreating {}.dispatch().await?;

    let attribute = attributes::create_with_uploads(Value::Object(data), uploads).await?;

    AttributeCreated { attribute }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.attributes.create-success", &[]));

    routes::redirect("admin.catalog.attributes.index")
}

/// `admin.catalog.attributes.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let attribute = Attribute::find_or_fail(id).await?;

    let mut attributes = match serde_json::to_value(&attribute)? {
        Value::Object(attributes) => attributes,
        _ => Map::new(),
    };

    let translations: Vec<Map<String, Value>> = laravel::db::table("attribute_translations")
        .filter(laravel::db::col("attribute_id").eq(id))
        .get::<(String, Option<String>)>()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(locale, name)| {
            let mut translation = Map::new();
            translation.insert("locale".to_owned(), json!(locale));
            translation.insert("name".to_owned(), json!(name));
            translation
        })
        .collect();
    attributes.insert("translations".to_owned(), json!(translations));

    let mut data = form_data();
    data.insert("attribute".to_owned(), Value::Object(attributes));

    Ok(crate::admin_ui::page("admin.catalog.attributes.edit", data).into_response())
}

/// `admin.catalog.attributes.options`: the attribute's options in sort order, each image swatch
/// linked to its stored file.
pub async fn options(Params(id): Params<u32>) -> laravel::Result<Json<Value>> {
    let attribute = Attribute::find_or_fail(id).await?;

    let options = AttributeOption::query()
        .filter(AttributeOption::attribute_id.eq(id))
        .order_by(AttributeOption::sort_order)
        .get()
        .await?;

    let mut json = Vec::with_capacity(options.len());
    for option in options {
        json.push(option_json(&attribute, option).await?);
    }
    let options = json;

    Ok(Json(Value::Array(options)))
}

/// An option as it serializes with its `swatch_value_url` and `swatch_file_name` appends.
async fn option_json(attribute: &Attribute, option: AttributeOption) -> laravel::Result<Value> {
    let is_image = attribute.swatch_type.as_deref() == Some("image");
    let swatch_value = option.swatch_value.clone().unwrap_or_default();

    let translations: Vec<Value> = laravel::db::table("attribute_option_translations")
        .select(["id", "attribute_option_id", "locale", "label", "swatch_alt"])
        .filter(laravel::db::col("attribute_option_id").eq(option.id))
        .order_by("id")
        .get::<(u32, u32, String, Option<String>, Option<String>)>()
        .await?
        .into_iter()
        .map(|(id, option_id, locale, label, swatch_alt)| {
            json!({
                "id": id,
                "attribute_option_id": option_id,
                "locale": locale,
                "label": label,
                "swatch_alt": swatch_alt,
            })
        })
        .collect();

    let mut json = serde_json::to_value(&option)?;

    if let Value::Object(fields) = &mut json {
        for field in ["label", "swatch_alt"] {
            fields.insert(field.to_owned(), translated(&translations, field));
        }
        fields.insert(
            "swatch_value_url".to_owned(),
            if is_image && !swatch_value.is_empty() {
                json!(storage::url(&swatch_value))
            } else {
                Value::Null
            },
        );
        fields.insert(
            "swatch_file_name".to_owned(),
            json!(if is_image {
                media_file_name::file_name(&swatch_value)
            } else {
                String::new()
            }),
        );
        fields.insert("translations".to_owned(), Value::Array(translations));
    }

    Ok(json)
}

/// `Translatable::getAttributeOrFallback($field)`: the current locale's value, else the fallback
/// locale's (`use_fallback` and `use_property_fallback` are on).
fn translated(translations: &[Value], field: &str) -> Value {
    let current = core::current()
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_default();
    let value_in = |locale: &str| {
        translations
            .iter()
            .find(|translation| translation["locale"] == locale)
            .map(|translation| translation[field].clone())
    };
    let is_empty = |value: &Value| value.is_null() || value.as_str() == Some("");

    let own = value_in(&current);

    match own {
        Some(value) if !is_empty(&value) => value,
        own => value_in(FALLBACK_LOCALE)
            .filter(|value| !is_empty(value))
            .or(own)
            .unwrap_or(Value::Null),
    }
}

/// `config('translatable.fallback_locale')`.
const FALLBACK_LOCALE: &str = "en";

/// `admin.catalog.attributes.update`.
pub async fn update(session: Session, Params(id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    request.validate::<UpdateAttribute>().await?;

    let mut data = request_data(true);
    let uploads = attach_swatch_uploads(&mut data).await?;

    AttributeUpdating { id }.dispatch().await?;

    let attribute = attributes::update_with_uploads(Value::Object(data), id, uploads).await?;

    AttributeUpdated { attribute }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.attributes.update-success", &[]));

    routes::redirect("admin.catalog.attributes.index")
}

/// `admin.catalog.attributes.delete`: system attributes are never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let attribute = Attribute::find_or_fail(id).await?;

    if !attribute.is_user_defined {
        let body = json!({ "message": trans("admin::app.catalog.attributes.user-define-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    let deleted = async {
        AttributeDeleting { id }.dispatch().await?;

        attributes::delete(id).await?;

        AttributeDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => {
            Ok(Json(json!({ "message": trans("admin::app.catalog.attributes.delete-success", &[]) })).into_response())
        }
        Err(_) => {
            let body = json!({ "message": trans("admin::app.catalog.attributes.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}

/// `admin.catalog.attributes.mass_delete`: nothing is deleted when one of the attributes is a
/// system attribute.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    for index in &form.indices {
        let attribute = Attribute::find(*index).await?;

        if !attribute.is_some_and(|attribute| attribute.is_user_defined) {
            let body = json!({ "message": trans("admin::app.catalog.attributes.delete-failed", &[]) });

            return Ok((StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response());
        }
    }

    let deleted = async {
        for index in &form.indices {
            AttributeDeleting { id: *index }.dispatch().await?;

            attributes::delete(*index).await?;

            AttributeDeleted { id: *index }.dispatch().await?;
        }

        Ok::<(), laravel::Error>(())
    };

    match deleted.await {
        Ok(()) => Ok(Json(json!({
            "message": trans("admin::app.catalog.attributes.index.datagrid.mass-delete-success", &[]),
        }))
        .into_response()),
        Err(_) => {
            let body = json!({ "message": trans("admin::app.catalog.attributes.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
