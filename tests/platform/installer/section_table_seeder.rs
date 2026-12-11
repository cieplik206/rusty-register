//! Port of `Installer/tests/Feature/SectionTableSeederTest.php`.
//!
//! `Section::with('translations')` becomes each section's translations queried by `section_id`.
//! The Rust `regex` crate has no back-references, so `#^section (\d+) -> sections/\1$#` captures
//! both ids and compares them. `Storage::fake()` fakes Bagisto's default disk, which is `public`
//! (`config/filesystems.php`); the Rust seeders store on the `public` disk by name, so that disk
//! is the one faked and read.

use app::models::theme::{Section, SectionTranslation};
use app::seeders::InstallParameters;
use app::seeders::installer::shop;
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::validation::regex::Regex;
use serde_json::Value;

/// Bagisto's default disk.
const PUBLIC_DISK: &str = "public";

/// Reduce a recorded media value to the path it names on the disk.
fn seeded_media_disk_path(value: &str) -> String {
    Regex::new(r"^(?:/?storage/|__media__/|/)")
        .expect("the pattern compiles")
        .replace(value.trim(), "")
        .into_owned()
}

/// A translation's options as an array, like PHP's `(array) $translation->options`.
fn options_of(translation: &SectionTranslation) -> serde_json::Map<String, Value> {
    match &translation.options {
        Some(Value::Object(options)) => options.clone(),
        _ => serde_json::Map::new(),
    }
}

/// The images a translation's options list.
fn images_of(options: &serde_json::Map<String, Value>) -> Vec<Value> {
    match options.get("images") {
        Some(Value::Array(images)) => images.clone(),
        Some(Value::Object(images)) => images.values().cloned().collect(),
        _ => Vec::new(),
    }
}

/// `(string) $value`.
fn string_of(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Null) | None => String::new(),
        Some(value) => value.to_string(),
    }
}

/// Each section with its translations.
async fn sections_with_translations() -> laravel::Result<Vec<(Section, Vec<SectionTranslation>)>> {
    let mut sections = Vec::new();

    for section in Section::query().get().await? {
        let translations = SectionTranslation::query()
            .filter(SectionTranslation::section_id.eq(section.id))
            .get()
            .await?;

        sections.push((section, translations));
    }

    Ok(sections)
}

/// The section ids every seeded media path is filed under, as "section {id} -> sections/{directory}".
async fn seeded_media_ownership() -> laravel::Result<Vec<String>> {
    let directory_pattern = Regex::new(r"sections/(\d+)/").expect("the pattern compiles");

    let mut ownership: Vec<String> = Vec::new();

    for (section, translations) in sections_with_translations().await? {
        for translation in &translations {
            let options = options_of(translation);

            let mut directories: Vec<String> = Vec::new();

            for image in images_of(&options) {
                let image = string_of(image.get("image"));

                directories.extend(
                    directory_pattern
                        .captures_iter(&image)
                        .map(|captures| captures[1].to_owned()),
                );
            }

            for key in ["html", "css"] {
                let markup = string_of(options.get(key));

                directories.extend(
                    directory_pattern
                        .captures_iter(&markup)
                        .map(|captures| captures[1].to_owned()),
                );
            }

            let mut unique: Vec<String> = Vec::new();
            for directory in directories {
                if !unique.contains(&directory) {
                    unique.push(directory);
                }
            }

            for directory in unique {
                ownership.push(format!("section {} -> sections/{directory}", section.id));
            }
        }
    }

    let mut unique = Vec::new();
    for entry in ownership {
        if !unique.contains(&entry) {
            unique.push(entry);
        }
    }

    Ok(unique)
}

/// `(new SectionTableSeeder)->run(['default_locale' => 'en', 'allowed_locales' => ['en']])`.
async fn run_seeder() -> laravel::Result<()> {
    let params = InstallParameters {
        default_locale: "en".to_owned(),
        allowed_locales: vec!["en".to_owned()],
        ..InstallParameters::default()
    };

    shop::seed(&params).await
}

// ============================================================================
// Media Ownership
// ============================================================================

#[laravel::test]
async fn should_file_every_seeded_upload_under_the_section_that_owns_it(_app: Application) -> laravel::Result<()> {
    storage::fake(PUBLIC_DISK)?;

    run_seeder().await?;

    let entry_pattern = Regex::new(r"^section (\d+) -> sections/(\d+)$").expect("the pattern compiles");

    let misfiled: Vec<String> = seeded_media_ownership()
        .await?
        .into_iter()
        .filter(|entry| {
            !entry_pattern
                .captures(entry)
                .is_some_and(|captures| captures[1] == captures[2])
        })
        .collect();

    assert!(misfiled.is_empty(), "misfiled uploads: {misfiled:?}");
    Ok(())
}

#[laravel::test]
async fn should_store_every_seeded_upload_it_records_a_path_for(_app: Application) -> laravel::Result<()> {
    storage::fake(PUBLIC_DISK)?;

    run_seeder().await?;

    let disk = storage::disk(PUBLIC_DISK)?;

    let markup_pattern = Regex::new(r#"(?:__media__/|/storage/|/)?(themes/\S+?)["\s)]"#).expect("the pattern compiles");

    let mut missing: Vec<String> = Vec::new();

    for (_section, translations) in sections_with_translations().await? {
        for translation in &translations {
            let options = options_of(translation);

            for image in images_of(&options) {
                let path = seeded_media_disk_path(&string_of(image.get("image")));

                if !path.is_empty() && !disk.exists(&path).await? {
                    missing.push(path);
                }
            }

            let html = string_of(options.get("html"));

            for captures in markup_pattern.captures_iter(&html) {
                let path = captures[1].to_owned();

                if !disk.exists(&path).await? {
                    missing.push(path);
                }
            }
        }
    }

    assert!(missing.is_empty(), "missing uploads: {missing:?}");
    Ok(())
}
