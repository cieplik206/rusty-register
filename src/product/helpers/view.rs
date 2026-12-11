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
    use std::collections::{BTreeSet, HashMap};

    let visible: Vec<_> = product
        .attributes
        .iter()
        .filter(|attribute| attribute.is_visible_on_front)
        .map(|attribute| (attribute, product.value(&attribute.code)))
        .collect();
    if visible.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<_> = visible.iter().map(|(attribute, _)| attribute.id).collect();
    let mut names = HashMap::<_, Vec<_>>::new();
    for row in AttributeTranslation::query()
        .filter(AttributeTranslation::attribute_id.is_in(&ids))
        .get()
        .await?
    {
        names.entry(row.attribute_id).or_default().push(row);
    }
    let option_ids: BTreeSet<_> = visible
        .iter()
        .filter(|(a, _)| matches!(a.r#type.as_str(), "select" | "multiselect" | "checkbox"))
        .flat_map(|(_, value)| selected_ids(value))
        .collect();
    let mut labels = HashMap::new();
    if !option_ids.is_empty() {
        let ids: Vec<_> = option_ids.into_iter().collect();
        let existing: Vec<u32> = AttributeOption::query()
            .filter(AttributeOption::id.is_in(&ids))
            .pluck(AttributeOption::id)
            .await?;
        let mut translations = HashMap::<_, Vec<_>>::new();
        for row in AttributeOptionTranslation::query()
            .filter(AttributeOptionTranslation::attribute_option_id.is_in(&existing))
            .get()
            .await?
        {
            translations.entry(row.attribute_option_id).or_default().push(row);
        }
        for id in existing {
            let label = translated(
                translations.get(&id).map(Vec::as_slice).unwrap_or_default(),
                |t| t.locale.as_str(),
                |t| t.label.clone(),
            );
            labels.insert(id, label.filter(|label| !label.is_empty()));
        }
    }

    let mut data = Vec::new();
    for (attribute, mut value) in visible {
        if attribute.r#type == "boolean" {
            value = json!(if is_empty(&value) { "No" } else { "Yes" });
        } else if !is_empty(&value) {
            if attribute.r#type == "select" {
                if let Some(label) = display(&value).parse::<u32>().ok().and_then(|id| labels.get(&id)) {
                    match label {
                        Some(label) => value = json!(label),
                        None => continue,
                    }
                }
            } else if attribute.r#type == "multiselect" || attribute.r#type == "checkbox" {
                let values: Vec<_> = selected_ids(&value)
                    .iter()
                    .filter_map(|id| labels.get(id)?.as_deref())
                    .collect();
                value = json!(values.join(", "));
            }
        }
        let name = translated(
            names.get(&attribute.id).map(Vec::as_slice).unwrap_or_default(),
            |t| t.locale.as_str(),
            |t| t.name.clone(),
        );
        data.push(json!({
            "id": attribute.id,
            "code": attribute.code,
            "label": name,
            "value": value,
            "admin_name": attribute.admin_name,
            "type": attribute.r#type,
        }));
    }

    Ok(data)
}

fn selected_ids(value: &Value) -> std::collections::BTreeSet<u32> {
    display(value)
        .split(',')
        .filter_map(|id| id.trim().parse().ok())
        .collect()
}
