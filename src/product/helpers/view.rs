//! Port of `packages/Webkul/Product/src/Helpers/View.php`.

use serde_json::{Value, json};

use crate::models::attribute::{Attribute, AttributeOption, AttributeOptionTranslation, AttributeTranslation};
use crate::product::data::{ProductData, is_empty};
use crate::shop::resources::translated;
use crate::support::core::config::display;

/// `$attribute->name`: the translation of the current locale, else of the fallback locale.
pub async fn attribute_name(attribute: &Attribute) -> laravel::Result<Option<String>> {
    let translations = AttributeTranslation::query()
        .filter(AttributeTranslation::attribute_id.eq(attribute.id))
        .get()
        .await?;

    Ok(translated(
        &translations,
        |translation| translation.locale.as_str(),
        |translation| translation.name.clone(),
    ))
}

/// `$attributeOption->label`: the translation of the current locale, else of the fallback
/// locale.
pub async fn option_label(option: &AttributeOption) -> laravel::Result<Option<String>> {
    option_translation(option, |translation| translation.label.clone()).await
}

/// `$attributeOption->swatch_alt`.
pub async fn option_swatch_alt(option: &AttributeOption) -> laravel::Result<Option<String>> {
    option_translation(option, |translation| translation.swatch_alt.clone()).await
}

async fn option_translation(
    option: &AttributeOption,
    value_of: impl Fn(&AttributeOptionTranslation) -> Option<String>,
) -> laravel::Result<Option<String>> {
    let translations = AttributeOptionTranslation::query()
        .filter(AttributeOptionTranslation::attribute_option_id.eq(option.id))
        .get()
        .await?;

    Ok(translated(
        &translations,
        |translation| translation.locale.as_str(),
        value_of,
    ))
}

/// Port of `View::getAdditionalData`: the product's attributes shown on the storefront, each with
/// its value as the shopper reads it (option labels, `Yes`/`No`).
pub async fn get_additional_data(product: &ProductData) -> laravel::Result<Vec<Value>> {
    let mut data = Vec::new();

    for attribute in product
        .attributes
        .iter()
        .filter(|attribute| attribute.is_visible_on_front)
    {
        let mut value = product.value(&attribute.code);

        if attribute.r#type == "boolean" {
            value = json!(if is_empty(&value) { "No" } else { "Yes" });
        } else if !is_empty(&value) {
            if attribute.r#type == "select" {
                let option = match display(&value).parse::<u32>() {
                    Ok(id) => AttributeOption::find(id).await?,
                    Err(_) => None,
                };

                if let Some(option) = option {
                    match option_label(&option).await?.filter(|label| !label.is_empty()) {
                        Some(label) => value = json!(label),
                        None => continue,
                    }
                }
            } else if attribute.r#type == "multiselect" || attribute.r#type == "checkbox" {
                let ids: Vec<u32> = display(&value)
                    .split(',')
                    .filter_map(|id| id.trim().parse().ok())
                    .collect();

                let options = AttributeOption::query()
                    .filter(AttributeOption::id.is_in(ids))
                    .order_by(AttributeOption::id)
                    .get()
                    .await?;

                let mut labels = Vec::new();
                for option in &options {
                    if let Some(label) = option_label(option).await?.filter(|label| !label.is_empty()) {
                        labels.push(label);
                    }
                }

                value = json!(labels.join(", "));
            }
        }

        data.push(json!({
            "id": attribute.id,
            "code": attribute.code,
            "label": attribute_name(attribute).await?,
            "value": value,
            "admin_name": attribute.admin_name,
            "type": attribute.r#type,
        }));
    }

    Ok(data)
}
