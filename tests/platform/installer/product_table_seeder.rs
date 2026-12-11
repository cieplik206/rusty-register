//! Port of `Installer/tests/Feature/ProductTableSeederTest.php`.
//!
//! PHP subclasses the seeder to capture the rows `bulkInsert` would write. The Rust seeder builds
//! the `product_attribute_values` rows with `attribute_value_rows` before inserting them, so the
//! test takes those rows and counts them per attribute code, as PHP counts the captured ones.

use std::collections::HashMap;

use app::models::attribute::Attribute;
use app::seeders::installer::product::attribute_value_rows;
use laravel::testing::prelude::*;

/// The attribute value rows the seeder builds for the given locales, counted per attribute code.
async fn seeded_attribute_counts(locales: &[&str], default_locale: &str) -> laravel::Result<HashMap<String, usize>> {
    let locales: Vec<String> = locales.iter().map(|locale| (*locale).to_owned()).collect();

    let rows = attribute_value_rows(&locales, default_locale).await?;

    let codes: HashMap<u64, String> = Attribute::query()
        .get()
        .await?
        .into_iter()
        .map(|attribute| (u64::from(attribute.id), attribute.code))
        .collect();

    let mut counts = HashMap::new();

    for row in rows {
        let code = row
            .get("attribute_id")
            .and_then(serde_json::Value::as_u64)
            .and_then(|id| codes.get(&id).cloned())
            .unwrap_or_default();

        *counts.entry(code).or_insert(0) += 1;
    }

    Ok(counts)
}

#[laravel::test]
async fn should_seed_the_non_translatable_attributes_when_english_is_not_an_allowed_locale(
    _app: Application,
) -> laravel::Result<()> {
    let counts = seeded_attribute_counts(&["ar"], "ar").await?;

    for code in ["status", "visible_individually", "price", "sku"] {
        assert!(
            counts.get(code).copied().unwrap_or(0) > 0,
            "no `{code}` value is seeded"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_seed_the_same_non_translatable_attributes_whichever_locales_are_chosen(
    _app: Application,
) -> laravel::Result<()> {
    let with_english = seeded_attribute_counts(&["en", "ar"], "ar").await?;

    let without_english = seeded_attribute_counts(&["ar"], "ar").await?;

    for code in ["status", "visible_individually", "price", "sku"] {
        assert_eq!(
            without_english.get(code).copied().unwrap_or(0),
            with_english.get(code).copied().unwrap_or(0),
            "`{code}`"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_seed_the_translatable_attributes_once_per_allowed_locale(_app: Application) -> laravel::Result<()> {
    let single = seeded_attribute_counts(&["ar"], "ar").await?;

    let double = seeded_attribute_counts(&["en", "ar"], "ar").await?;

    assert_eq!(double["name"], single["name"] * 2);
    assert_eq!(double["url_key"], single["url_key"] * 2);
    Ok(())
}
