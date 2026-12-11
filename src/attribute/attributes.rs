//! Port of `packages/Webkul/Attribute/src/Repositories/AttributeRepository.php` and the parts of
//! the `Attribute` and `AttributeFamily` models the catalog reads attributes through.

use laravel::db::{self, col};
use serde_json::Value;

use super::attribute_options::{self, AttributeOptionData, SwatchValue};
use crate::models::attribute::{Attribute, AttributeFamily};
use crate::support::core::config::{display, is_truthy};
use crate::support::core::repositories::fill;

/// `Attribute::$attributeTypeFields`: the `product_attribute_values` column an attribute of the
/// type keeps its value in.
pub fn column_name(attribute_type: &str) -> &'static str {
    match attribute_type {
        "price" => "float_value",
        "boolean" => "boolean_value",
        "select" => "integer_value",
        "datetime" => "datetime_value",
        "date" => "date_value",
        _ => "text_value",
    }
}

impl Attribute {
    /// `$attribute->column_name`.
    pub fn column_name(&self) -> &'static str {
        column_name(&self.r#type)
    }
}

/// The ids of the attributes mapped to a group of the family, as
/// `AttributeFamily::custom_attributes()` joins them.
fn family_attribute_ids(family_id: u32) -> db::Builder {
    db::table("attribute_group_mappings")
        .join(
            "attribute_groups",
            col("attribute_group_mappings.attribute_group_id").eq(col("attribute_groups.id")),
        )
        .filter(col("attribute_groups.attribute_family_id").eq(family_id))
        .select(["attribute_group_mappings.attribute_id"])
}

/// `$family->custom_attributes`: every attribute mapped to one of the family's groups.
pub async fn family_attributes(family_id: Option<u32>) -> laravel::Result<Vec<Attribute>> {
    let Some(family_id) = family_id else {
        return Ok(Vec::new());
    };

    Attribute::query()
        .filter(Attribute::id.is_in(family_attribute_ids(family_id)))
        .order_by(Attribute::id)
        .get()
        .await
}

/// `$family->configurable_attributes`: the family's configurable select attributes.
pub async fn configurable_attributes(family_id: u32) -> laravel::Result<Vec<Attribute>> {
    Attribute::query()
        .filter(Attribute::id.is_in(family_attribute_ids(family_id)))
        .filter(Attribute::is_configurable.eq(true))
        .filter(Attribute::r#type.eq("select"))
        .order_by(Attribute::id)
        .get()
        .await
}

/// `AttributeRepository::findOneByField('code', $code)`.
pub async fn find_by_code(code: &str) -> laravel::Result<Option<Attribute>> {
    Attribute::first_where(Attribute::code.eq(code)).await
}

/// `AttributeRepository::findWhereIn('code', $codes)`.
pub async fn find_by_codes(codes: &[String]) -> laravel::Result<Vec<Attribute>> {
    Attribute::query()
        .filter(Attribute::code.is_in(codes))
        .order_by(Attribute::id)
        .get()
        .await
}

impl AttributeFamily {
    /// `$family->custom_attributes`.
    pub async fn custom_attributes(&self) -> laravel::Result<Vec<Attribute>> {
        family_attributes(Some(self.id)).await
    }
}

/// `Attribute::$fillable`.
const FILLABLE: [&str; 18] = [
    "code",
    "admin_name",
    "type",
    "enable_wysiwyg",
    "position",
    "is_required",
    "is_unique",
    "validation",
    "regex",
    "value_per_locale",
    "value_per_channel",
    "default_value",
    "is_filterable",
    "is_configurable",
    "is_visible_on_front",
    "is_user_defined",
    "swatch_type",
    "is_comparable",
];

/// `Attribute::$translatedAttributes`.
const TRANSLATED_ATTRIBUTES: [&str; 1] = ["name"];

/// The types whose values are picked from options.
const OPTION_TYPES: [&str; 3] = ["checkbox", "select", "multiselect"];

/// Port of `AttributeRepository::create`: the attribute, its translations, and the options of an
/// option type.
pub async fn create(data: Value) -> laravel::Result<Attribute> {
    create_with_uploads(data, Vec::new()).await
}

/// `create` with the swatch images the form uploaded, by option key: PHP finds them in the
/// option inputs as `UploadedFile`s.
pub async fn create_with_uploads(data: Value, mut uploads: Vec<(String, SwatchValue)>) -> laravel::Result<Attribute> {
    let mut data = apply_attribute_type_rules(data);

    let options = data
        .as_object_mut()
        .and_then(|data| data.remove("options"))
        .unwrap_or(Value::Null);

    let id = db::table("attributes")
        .insert_get_id(
            fill::fillable_row("attributes", &data, &FILLABLE)
                .await?
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u32::try_from(id).unwrap_or_default();

    fill::fill_translations(
        "attribute_translations",
        "attribute_id",
        u64::from(id),
        &data,
        &TRANSLATED_ATTRIBUTES,
        false,
    )
    .await?;

    let attribute = Attribute::find_or_fail(id).await?;

    if OPTION_TYPES.contains(&attribute.r#type.as_str()) {
        for (key, option_inputs) in php_items(&options) {
            let option = option_data(Some(attribute.id), &key, option_inputs, &mut uploads);

            attribute_options::create_translated(option, option_inputs).await?;
        }
    }

    Ok(attribute)
}

/// Port of `AttributeRepository::update`: the attribute, its translations, and its options: new
/// ones created, deleted ones removed and the rest updated.
pub async fn update(data: Value, id: u32) -> laravel::Result<Attribute> {
    update_with_uploads(data, id, Vec::new()).await
}

/// `update` with the swatch images the form uploaded, by option key.
pub async fn update_with_uploads(
    data: Value,
    id: u32,
    mut uploads: Vec<(String, SwatchValue)>,
) -> laravel::Result<Attribute> {
    let data = apply_attribute_type_rules(data);

    Attribute::find_or_fail(id).await?;

    let values = fill::fillable_row("attributes", &data, &FILLABLE).await?;
    db::table("attributes")
        .filter(col("id").eq(id))
        .update(values.set("updated_at", laravel::now()))
        .await?;

    fill::fill_translations(
        "attribute_translations",
        "attribute_id",
        u64::from(id),
        &data,
        &TRANSLATED_ATTRIBUTES,
        false,
    )
    .await?;

    let attribute = Attribute::find_or_fail(id).await?;

    if !OPTION_TYPES.contains(&attribute.r#type.as_str()) {
        return Ok(attribute);
    }

    let Some(options) = data.get("options").filter(|options| !options.is_null()) else {
        return Ok(attribute);
    };

    for (option_id, option_inputs) in php_items(options) {
        if display(&option_inputs["isNew"]) == "true" {
            let option = option_data(Some(attribute.id), &option_id, option_inputs, &mut uploads);

            attribute_options::create_translated(option, option_inputs).await?;
        } else if display(&option_inputs["isDelete"]) == "true" {
            attribute_options::delete(option_id.parse().unwrap_or_default()).await?;
        } else {
            let option = option_data(None, &option_id, option_inputs, &mut uploads);

            attribute_options::update_translated(option, option_inputs, option_id.parse().unwrap_or_default()).await?;
        }
    }

    Ok(attribute)
}

/// `array_merge(['attribute_id' => $attribute->id], $optionInputs)`, with the option's uploaded
/// swatch.
fn option_data(
    attribute_id: Option<u32>,
    key: &str,
    inputs: &Value,
    uploads: &mut Vec<(String, SwatchValue)>,
) -> AttributeOptionData {
    let mut option = AttributeOptionData::from_inputs(attribute_id, inputs);

    if let Some(index) = uploads.iter().position(|(upload_key, _)| upload_key == key) {
        option.swatch_value = Some(uploads.remove(index).1);
    }

    option
}

/// Port of `AttributeRepository::delete` (Prettus' `delete($id)`): the attribute, with its
/// translations and options.
pub async fn delete(id: u32) -> laravel::Result<()> {
    Attribute::find_or_fail(id).await?.delete().await
}

/// Port of `AttributeRepository::applyAttributeTypeRules`: configurable attributes never vary per
/// channel or locale, only option, price and boolean attributes filter, and option-based
/// attributes have no per-locale values.
pub fn apply_attribute_type_rules(mut data: Value) -> Value {
    let Some(fields) = data.as_object_mut() else {
        return data;
    };

    if fields.get("is_configurable").is_some_and(is_truthy) {
        fields.insert("value_per_channel".to_owned(), Value::Bool(false));
        fields.insert("value_per_locale".to_owned(), Value::Bool(false));
    }

    let r#type = fields.get("type").map(display).unwrap_or_default();

    if !["price", "checkbox", "select", "multiselect", "boolean"].contains(&r#type.as_str()) {
        fields.insert("is_filterable".to_owned(), Value::Bool(false));
    }

    if ["checkbox", "select", "multiselect", "boolean"].contains(&r#type.as_str()) {
        fields.remove("value_per_locale");
    }

    data
}

/// `foreach ($array as $key => $value)` over a PHP array sent as a JSON list or object.
pub fn php_items(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item))
            .collect(),
        Value::Object(items) => items.iter().map(|(key, item)| (key.clone(), item)).collect(),
        _ => Vec::new(),
    }
}
