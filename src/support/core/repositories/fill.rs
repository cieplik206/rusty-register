//! Eloquent's mass assignment as the repositories use it: `fill($attributes)` over a model's
//! `$fillable`, and `Astrotomic\Translatable\Translatable::fill`'s split of the translated
//! attributes by locale.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value};

/// The columns of `fillable` that `data` carries, as `fill($data)` assigns them.
pub fn fillable(data: &Value, fillable: &[&str]) -> Values {
    fillable
        .iter()
        .filter_map(|column| Some((*column, data.get(column)?)))
        .fold(Values::new(), |values, (column, value)| set(values, column, value))
}

/// `fillable` for a row of `table`. Bagisto runs MySQL without strict mode
/// (`database.connections.mysql.strict` is false), which stores an empty string from a form as `0`
/// in a numeric or boolean column; PostgreSQL refuses `''` for those types.
pub async fn fillable_row(table: &str, data: &Value, fillable: &[&str]) -> laravel::Result<Values> {
    let numeric = numeric_columns(table).await?;

    Ok(fillable
        .iter()
        .filter_map(|column| Some((*column, data.get(column)?)))
        .fold(Values::new(), |values, (column, value)| match value {
            Value::String(text) if text.is_empty() && numeric.iter().any(|name| name == column) => {
                values.set(column, "0")
            }
            _ => set(values, column, value),
        }))
}

/// The columns of `table` whose type MySQL coerces an empty string to `0` for.
async fn numeric_columns(table: &str) -> laravel::Result<Vec<String>> {
    const NUMERIC_TYPES: [&str; 7] = [
        "smallint",
        "integer",
        "bigint",
        "numeric",
        "real",
        "double precision",
        "boolean",
    ];

    Ok(db::default_connection()?
        .schema()
        .columns(table)
        .await?
        .into_iter()
        .filter(|column| NUMERIC_TYPES.iter().any(|kind| column.type_name.starts_with(kind)))
        .map(|column| column.name)
        .collect())
}

/// Whether `data` carries any column of `fillable`.
pub fn fills_any(data: &Value, fillable: &[&str]) -> bool {
    fillable.iter().any(|column| data.get(column).is_some())
}

/// `$model->{$column} = $value` for a value from a request: scalars as they are and arrays as
/// JSON. Numbers and booleans go as text (`1`, `0`), like PDO's untyped PostgreSQL parameters, so
/// the column's type reads them: `1` fills a boolean column as well as an integer one.
pub fn set(values: Values, column: &str, value: &Value) -> Values {
    match value {
        Value::Null => values.set(column, None::<String>),
        Value::Bool(flag) => values.set(column, if *flag { "1" } else { "0" }),
        Value::Number(number) => values.set(column, number.to_string()),
        Value::String(text) => values.set(column, text.as_str()),
        Value::Array(_) | Value::Object(_) => values.set(column, value),
    }
}

/// `Translatable::fill($attributes)`: the translated attributes `data` assigns, by locale. A key
/// naming a locale carries that locale's attributes; a translated attribute on its own belongs to
/// `current_locale`, and `name:fr` to the locale after the colon.
pub fn translations(
    data: &Value,
    translated: &[&str],
    locales: &[String],
    current_locale: &str,
) -> Vec<(String, Map<String, Value>)> {
    let mut by_locale: Vec<(String, Map<String, Value>)> = Vec::new();

    let mut assign = |locale: &str, attribute: &str, value: &Value| {
        let index = match by_locale.iter().position(|(code, _)| code == locale) {
            Some(index) => index,
            None => {
                by_locale.push((locale.to_owned(), Map::new()));
                by_locale.len() - 1
            }
        };

        by_locale[index].1.insert(attribute.to_owned(), value.clone());
    };

    let Some(data) = data.as_object() else {
        return by_locale;
    };

    for (key, value) in data {
        if locales.contains(key)
            && let Some(attributes) = value.as_object()
        {
            for (attribute, value) in attributes {
                if translated.contains(&attribute.as_str()) {
                    assign(key, attribute, value);
                }
            }

            continue;
        }

        let (attribute, locale) = key.split_once(':').unwrap_or((key, current_locale));

        if locales.iter().any(|code| code == locale) && translated.contains(&attribute) {
            assign(locale, attribute, value);
        }
    }

    by_locale
}

/// `Translatable::saveTranslations()`: each locale's translation row is updated, or created for
/// the model when it has none.
pub async fn save_translations(
    table: &str,
    foreign_key: &str,
    id: u64,
    translations: &[(String, Map<String, Value>)],
) -> laravel::Result<()> {
    save_translation_rows(table, foreign_key, id, translations, true).await
}

/// `Translatable::saveTranslations()` for a translation model with `$timestamps = false`.
pub async fn save_untimed_translations(
    table: &str,
    foreign_key: &str,
    id: u64,
    translations: &[(String, Map<String, Value>)],
) -> laravel::Result<()> {
    save_translation_rows(table, foreign_key, id, translations, false).await
}

async fn save_translation_rows(
    table: &str,
    foreign_key: &str,
    id: u64,
    translations: &[(String, Map<String, Value>)],
    timestamps: bool,
) -> laravel::Result<()> {
    for (locale, attributes) in translations {
        let values = attributes.iter().fold(Values::new(), |values, (attribute, value)| {
            set(values, attribute, value)
        });

        let existing = db::table(table)
            .filter(col(foreign_key).eq(id))
            .filter(col("locale").eq(locale.as_str()))
            .exists()
            .await?;

        if existing {
            let values = if timestamps {
                values.set("updated_at", laravel::now())
            } else {
                values
            };

            db::table(table)
                .filter(col(foreign_key).eq(id))
                .filter(col("locale").eq(locale.as_str()))
                .update(values)
                .await?;
        } else {
            let values = values.set(foreign_key, id).set("locale", locale.as_str());
            let values = if timestamps {
                values
                    .set("created_at", laravel::now())
                    .set("updated_at", laravel::now())
            } else {
                values
            };

            db::table(table).insert(values).await?;
        }
    }

    Ok(())
}

/// `$model->relation()->sync($ids)`: the pivot rows of the model become exactly `ids`.
pub async fn sync(pivot: &str, foreign_key: &str, id: u64, related_key: &str, ids: &Value) -> laravel::Result<()> {
    let ids: Vec<i64> = ids
        .as_array()
        .map(|ids| ids.iter().filter_map(integer).collect())
        .unwrap_or_default();

    let current: Vec<i64> = db::table(pivot)
        .select([related_key])
        .filter(col(foreign_key).eq(id))
        .get::<(i64,)>()
        .await?
        .into_iter()
        .map(|(related,)| related)
        .collect();

    let detached: Vec<i64> = current
        .iter()
        .copied()
        .filter(|related| !ids.contains(related))
        .collect();

    if !detached.is_empty() {
        db::table(pivot)
            .filter(col(foreign_key).eq(id))
            .filter(col(related_key).is_in(detached))
            .delete()
            .await?;
    }

    let mut attached: Vec<i64> = Vec::new();

    for related in ids {
        if !current.contains(&related) && !attached.contains(&related) {
            attached.push(related);
        }
    }

    for related in attached {
        db::table(pivot)
            .insert(Values::new().set(foreign_key, id).set(related_key, related))
            .await?;
    }

    Ok(())
}

/// PHP's integer reading of a request id (`"3"` or `3`).
pub fn integer(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

/// The codes `Translatable` knows as locales (`translatable.locales`): every locale of the store.
pub async fn translatable_locales() -> laravel::Result<Vec<String>> {
    Ok(super::locales::all()
        .await?
        .into_iter()
        .map(|locale| locale.code)
        .collect())
}

/// `Translatable::fill($data)` and `saveTranslations()` for a model of `id`: the translated
/// attributes `data` carries, saved by locale.
pub async fn fill_translations(
    table: &str,
    foreign_key: &str,
    id: u64,
    data: &Value,
    translated: &[&str],
    timestamps: bool,
) -> laravel::Result<()> {
    let locales = translatable_locales().await?;
    let translations = translations(data, translated, &locales, &crate::support::translator::locale());

    save_translation_rows(table, foreign_key, id, &translations, timestamps).await
}
