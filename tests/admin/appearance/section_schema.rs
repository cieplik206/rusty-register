//! Port of `packages/Webkul/Admin/tests/Feature/Appearance/SectionSchemaTest.php`.

use std::collections::HashSet;

use app::models::theme::Section;
use app::theme::{SectionTypeEnum, section_schema};
use laravel::testing::prelude::*;
use serde_json::Value;

use super::{default_channel, options_of, theme_of, theme_route};
use crate::support::{admin_session, login_as_admin};

/// The field's keys, labels and nested fields, checked the way `$walk` does.
fn walk(fields: &[Value]) {
    for field in fields {
        for key in ["key", "type", "label"] {
            assert!(field.get(key).is_some(), "the field {field} has a {key}");
        }

        let label = field["label"].as_str();

        assert!(label.is_some(), "the label of {field} is a string");
        assert!(
            !label.unwrap_or_default().contains("appearance.sections"),
            "the label of {field} is translated"
        );

        if let Some(nested) = field.get("fields").and_then(Value::as_array)
            && !nested.is_empty()
        {
            walk(nested);
        }
    }
}

// Schema

#[laravel::test]
async fn should_describe_every_section_type(_app: Application) -> laravel::Result<()> {
    for r#type in SectionTypeEnum::values() {
        assert!(
            !section_schema::for_(r#type, None).await?.is_empty(),
            "no schema for {type}"
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_give_every_field_a_key_a_type_and_a_translated_label(_app: Application) -> laravel::Result<()> {
    for fields in section_schema::all(None).await?.values() {
        walk(fields.as_array().map(Vec::as_slice).unwrap_or_default());
    }
    Ok(())
}

#[laravel::test]
async fn should_cover_every_key_the_stored_sections_actually_use_once_shaped_for_the_editor(
    _app: Application,
) -> laravel::Result<()> {
    let mut seen = HashSet::new();

    let sections: Vec<Section> = Section::query()
        .get()
        .await?
        .into_iter()
        .filter(|section| seen.insert(section.r#type.clone()))
        .collect();

    assert!(!sections.is_empty());

    for section in sections {
        let options = options_of(&section, "en").await?.unwrap_or_else(|| json!([]));

        let type_instance = section.type_instance().expect("the section's type is handled");

        let stored: Vec<String> = type_instance
            .prepare_for_editor(options)
            .as_object()
            .map(|options| options.keys().cloned().collect())
            .unwrap_or_default();

        let keys = section_schema::keys_for(&section.r#type, None).await?;

        let uncovered: Vec<String> = stored.into_iter().filter(|key| !keys.contains(key)).collect();

        assert!(
            uncovered.is_empty(),
            "{} stores keys the schema does not describe: {}",
            section.r#type,
            uncovered.join(", ")
        );
    }
    Ok(())
}

#[laravel::test]
async fn should_return_an_empty_schema_for_an_unknown_type(_app: Application) -> laravel::Result<()> {
    assert_eq!(section_schema::for_("not-a-type", None).await?, Vec::<Value>::new());
    Ok(())
}

#[laravel::test]
async fn should_describe_every_type_a_section_may_take(_app: Application) -> laravel::Result<()> {
    let mut described: Vec<String> = section_schema::all(None).await?.keys().cloned().collect();
    let mut values: Vec<String> = SectionTypeEnum::values().into_iter().map(str::to_owned).collect();

    described.sort();
    values.sort();

    assert_eq!(described, values);
    Ok(())
}

// Type Validation

#[laravel::test]
async fn should_accept_exactly_the_types_the_model_declares(app: Application) -> laravel::Result<()> {
    let admin = login_as_admin().await?;

    let channel = default_channel().await?;

    app.post(theme_route(
        "admin.appearance.sections.store",
        &theme_of(&channel),
        Some(&channel.code),
    ))
    .with_session(admin_session(&admin))
    .json(json!({
        "name": "Not A Real Type",
        "type": "carousel_of_carousels",
    }))
    .await
    .assert_invalid(&["type"]);
    Ok(())
}
