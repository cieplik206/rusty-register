//! `AttributeTableSeeder`: the system attributes and their names in every allowed locale.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

struct Attribute {
    id: i32,
    code: &'static str,
    name: &'static str,
    kind: &'static str,
    validation: Option<&'static str>,
    position: i32,
    is_required: bool,
    is_unique: bool,
    value_per_locale: bool,
    value_per_channel: bool,
    default_value: Option<i32>,
    is_filterable: bool,
    is_configurable: bool,
    is_user_defined: bool,
    is_visible_on_front: bool,
    is_comparable: bool,
    enable_wysiwyg: bool,
}

#[rustfmt::skip]
const ATTRIBUTES: [Attribute; 30] = [
    Attribute { id: 1, code: "sku", name: "sku", kind: "text", validation: None, position: 1, is_required: true, is_unique: true, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 2, code: "name", name: "name", kind: "text", validation: None, position: 3, is_required: true, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: true, enable_wysiwyg: false },
    Attribute { id: 3, code: "url_key", name: "url-key", kind: "text", validation: None, position: 4, is_required: true, is_unique: true, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 4, code: "tax_category_id", name: "tax-category", kind: "select", validation: None, position: 5, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 5, code: "new", name: "new", kind: "boolean", validation: None, position: 6, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 6, code: "featured", name: "featured", kind: "boolean", validation: None, position: 7, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 7, code: "visible_individually", name: "visible-individually", kind: "boolean", validation: None, position: 9, is_required: true, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 8, code: "status", name: "status", kind: "boolean", validation: None, position: 10, is_required: true, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 9, code: "short_description", name: "short-description", kind: "textarea", validation: None, position: 11, is_required: true, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: true },
    Attribute { id: 10, code: "description", name: "description", kind: "textarea", validation: None, position: 12, is_required: true, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: true, enable_wysiwyg: true },
    Attribute { id: 11, code: "price", name: "price", kind: "price", validation: Some("decimal"), position: 13, is_required: true, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: true, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: true, enable_wysiwyg: false },
    Attribute { id: 12, code: "cost", name: "cost", kind: "price", validation: Some("decimal"), position: 14, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 13, code: "special_price", name: "special-price", kind: "price", validation: Some("decimal"), position: 15, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 14, code: "special_price_from", name: "special-price-from", kind: "date", validation: None, position: 16, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 15, code: "special_price_to", name: "special-price-to", kind: "date", validation: None, position: 17, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 16, code: "meta_title", name: "meta-title", kind: "textarea", validation: None, position: 18, is_required: false, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 17, code: "meta_keywords", name: "meta-keywords", kind: "textarea", validation: None, position: 20, is_required: false, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 18, code: "meta_description", name: "meta-description", kind: "textarea", validation: None, position: 21, is_required: false, is_unique: false, value_per_locale: true, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 19, code: "length", name: "length", kind: "text", validation: Some("decimal"), position: 22, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 20, code: "width", name: "width", kind: "text", validation: Some("decimal"), position: 23, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 21, code: "height", name: "height", kind: "text", validation: Some("decimal"), position: 24, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 22, code: "weight", name: "weight", kind: "text", validation: Some("decimal"), position: 25, is_required: true, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 23, code: "color", name: "color", kind: "select", validation: None, position: 26, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: true, is_configurable: true, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 24, code: "size", name: "size", kind: "select", validation: None, position: 27, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: true, is_configurable: true, is_user_defined: true, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 25, code: "brand", name: "brand", kind: "select", validation: None, position: 28, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: true, is_configurable: false, is_user_defined: true, is_visible_on_front: true, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 26, code: "guest_checkout", name: "guest-checkout", kind: "boolean", validation: None, position: 8, is_required: true, is_unique: false, value_per_locale: false, value_per_channel: false, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 27, code: "product_number", name: "product-number", kind: "text", validation: None, position: 2, is_required: false, is_unique: true, value_per_locale: false, value_per_channel: false, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 28, code: "manage_stock", name: "manage-stock", kind: "boolean", validation: None, position: 1, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: Some(1), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 29, code: "allow_rma", name: "allow-rma", kind: "boolean", validation: None, position: 1, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: Some(0), is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
    Attribute { id: 30, code: "rma_rule_id", name: "rma-rules", kind: "select", validation: None, position: 5, is_required: false, is_unique: false, value_per_locale: false, value_per_channel: true, default_value: None, is_filterable: false, is_configurable: false, is_user_defined: false, is_visible_on_front: false, is_comparable: false, enable_wysiwyg: false },
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("attributes").delete().await?;
    db::table("attribute_translations").delete().await?;

    let now = laravel::now();

    let attributes: Vec<_> = ATTRIBUTES
        .iter()
        .map(|attribute| {
            values! {
                id: attribute.id,
                code: attribute.code,
                admin_name: name(attribute, &params.default_locale),
                "type": attribute.kind,
                validation: attribute.validation,
                position: attribute.position,
                is_required: attribute.is_required,
                is_unique: attribute.is_unique,
                value_per_locale: attribute.value_per_locale,
                value_per_channel: attribute.value_per_channel,
                default_value: attribute.default_value,
                is_filterable: attribute.is_filterable,
                is_configurable: attribute.is_configurable,
                is_user_defined: attribute.is_user_defined,
                is_visible_on_front: attribute.is_visible_on_front,
                is_comparable: attribute.is_comparable,
                enable_wysiwyg: attribute.enable_wysiwyg,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("attributes").insert(attributes).await?;

    for locale in &params.allowed_locales {
        let translations: Vec<_> = ATTRIBUTES
            .iter()
            .map(|attribute| {
                values! {
                    locale: locale,
                    name: name(attribute, locale),
                    attribute_id: attribute.id,
                }
            })
            .collect();

        db::table("attribute_translations").insert(translations).await?;
    }

    sync_sequences(&["attributes"]).await
}

fn name(attribute: &Attribute, locale: &str) -> String {
    trans(&format!("attribute.attributes.{}", attribute.name), locale)
}
