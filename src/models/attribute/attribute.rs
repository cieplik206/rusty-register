//! Port of `packages/Webkul/Attribute/src/Models/Attribute.php`.

use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use serde_json::Value;

use super::AttributeOption;
use crate::models::fake::lexify;
use crate::support::core::{self, rules::Regex};

/// `core()->getConfigData($field) ?? '2048'`, as the product form's size rules read it.
fn upload_size(field: &str) -> String {
    match core::try_current().map(|core| core.config_data(field)) {
        Some(Value::Null) | None => String::from("2048"),
        Some(value) => core::config::display(&value),
    }
}

#[model]
pub struct Attribute {
    pub id: u32,
    pub code: String,
    pub admin_name: String,
    pub r#type: String,
    pub swatch_type: Option<String>,
    pub validation: Option<String>,
    pub regex: Option<String>,
    pub position: Option<i32>,
    #[default]
    pub is_required: bool,
    #[default]
    pub is_unique: bool,
    #[default]
    pub is_filterable: bool,
    #[default]
    pub is_comparable: bool,
    #[default]
    pub is_configurable: bool,
    #[default]
    pub is_user_defined: bool,
    #[default]
    pub is_visible_on_front: bool,
    #[default]
    pub value_per_locale: bool,
    #[default]
    pub value_per_channel: bool,
    pub default_value: Option<i32>,
    #[default]
    pub enable_wysiwyg: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many]
    pub options: HasMany<AttributeOption>,
}

impl Attribute {
    /// Port of `Attribute::getValidationsAttribute` (`$attribute->validations`): the validation
    /// rules the product form is given for the attribute, as `{ required: true, ... }`.
    pub fn validations(&self) -> String {
        let mut validations = Vec::new();

        if self.is_required {
            validations.push(String::from("required: true"));
        }

        if self.r#type == "price" {
            validations.push(String::from("decimal: true"));
        }

        if self.r#type == "file" {
            let size = upload_size("catalog.products.attribute.file_attribute_upload_size");

            if !size.is_empty() {
                validations.push(format!("size:{size}"));
            }
        }

        if self.r#type == "image" {
            let size = upload_size("catalog.products.attribute.image_attribute_upload_size");

            if !size.is_empty() {
                validations.push(format!(
                    "size:{size}, mimes: [\"image/bmp\", \"image/jpeg\", \"image/jpg\", \"image/png\", \"image/webp\"]"
                ));
            }
        }

        let validation = self.validation.as_deref().unwrap_or_default();

        if validation == "regex" {
            let regex = self.regex.clone().map_or(Value::Null, Value::String);

            if Regex::is_usable(&regex) {
                validations.push(format!("regex: {}", self.regex.as_deref().unwrap_or_default()));
            }
        } else if !validation.is_empty() {
            validations.push(format!("{validation}: true"));
        }

        format!("{{ {} }}", validations.join(", "))
    }
}

/// Port of `Attribute/src/Database/Factories/AttributeFactory.php`.
#[factory(Attribute)]
pub struct AttributeFactory;

impl AttributeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Attribute> {
        let r#type = *fake.pick(&[
            "text",
            "textarea",
            "price",
            "boolean",
            "select",
            "multiselect",
            "datetime",
            "date",
            "image",
            "file",
            "checkbox",
        ]);

        create!(Attribute {
            admin_name: fake.word(),
            code: lexify(fake, "attr_??????????"),
            r#type,
            validation: "",
            position: fake.number(0..=9),
            is_required: false,
            is_unique: false,
            value_per_locale: false,
            value_per_channel: false,
            is_filterable: false,
            is_configurable: false,
            is_user_defined: true,
            is_visible_on_front: true,
        })
    }

    pub fn validation_numeric(self) -> Self {
        self.state(|attribute, _| attribute.validation("numeric"))
    }

    pub fn validation_email(self) -> Self {
        self.state(|attribute, _| attribute.validation("email"))
    }

    pub fn validation_decimal(self) -> Self {
        self.state(|attribute, _| attribute.validation("decimal"))
    }

    pub fn validation_url(self) -> Self {
        self.state(|attribute, _| attribute.validation("url"))
    }

    pub fn required(self) -> Self {
        self.state(|attribute, _| attribute.is_required(true))
    }

    pub fn unique(self) -> Self {
        self.state(|attribute, _| attribute.is_unique(true))
    }

    pub fn filterable(self) -> Self {
        self.state(|attribute, _| attribute.is_filterable(true))
    }

    pub fn configurable(self) -> Self {
        self.state(|attribute, _| attribute.is_configurable(true))
    }
}
