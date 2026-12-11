//! Astrotomic's `Translatable::fill` and `replicateWithTranslations` for the product's translated
//! relations (bundle options, downloadable links and samples, images).

use laravel::db::{self, Values, col};
use serde_json::Value;

use super::data::sql_value;
use crate::support::core;
use crate::support::translator;

/// `$model->fill($inputs)` of the translated `attributes`, then saved: each attribute given at the
/// top level is the current locale's, and each locale key holds that locale's attributes.
pub async fn save_translations(
    table: &str,
    foreign_key: &str,
    id: u32,
    inputs: &Value,
    attributes: &[&str],
) -> laravel::Result<()> {
    let Some(inputs) = inputs.as_object() else {
        return Ok(());
    };

    let core = core::load().await?;
    let mut translations: Vec<(String, Vec<(&str, Value)>)> = Vec::new();

    let given = |source: &serde_json::Map<String, Value>| -> Vec<(&str, Value)> {
        attributes
            .iter()
            .filter_map(|attribute| source.get(*attribute).map(|value| (*attribute, value.clone())))
            .collect()
    };

    let current = given(inputs);

    if !current.is_empty() {
        translations.push((translator::locale(), current));
    }

    for (key, value) in inputs {
        if core.locale_by_code(key).is_some()
            && let Some(translation) = value.as_object()
        {
            let fields = given(translation);

            if !fields.is_empty() {
                translations.push((key.clone(), fields));
            }
        }
    }

    for (locale, fields) in translations {
        let values = fields.iter().fold(Values::new(), |values, (attribute, value)| {
            values.set(*attribute, sql_value(value))
        });

        let existing: Option<u32> = db::table(table)
            .filter(col(foreign_key).eq(id))
            .filter(col("locale").eq(&locale))
            .value("id")
            .await?;

        match existing {
            Some(translation_id) => {
                db::table(table)
                    .filter(col("id").eq(translation_id))
                    .update(values)
                    .await?;
            }
            None => {
                db::table(table)
                    .insert(values.set(foreign_key, id).set("locale", locale))
                    .await?;
            }
        }
    }

    Ok(())
}
