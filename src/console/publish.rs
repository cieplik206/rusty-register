//! `rusty-register:publish`, the counterpart of Bagisto's `vendor:publish`: copies the files the
//! storefront and the admin panel read at run time into the application, which serves and
//! renders them from its own directory.
//!
//! Two kinds of files are published:
//!
//! - Files a shop may customise: views, translations, configuration data, theme assets and
//!   fonts. An existing file is kept unless `--force` is given, so a customised copy survives
//!   an update.
//! - Package-managed files, which a shop never edits: the admin panel's build
//!   (`public/themes/admin/panel`, with its Vite manifest), the theme the extensions bundle
//!   builds against, the extensions build configuration and add-on frontend sources
//!   (`resources/js/vendor/<package>`). They follow the same rule, and `--assets` replaces them
//!   with the installed package's versions, whole: each directory is written next to the old
//!   one and swapped in, so the manifest and the files it names always change together, and
//!   files of the previous build don't linger.
//!
//! A translation file the application already has is kept, but gains the keys the package added
//! since it was published, so new screens are translated in an upgraded shop; the application's
//! own lines stay as they are.
//!
//! The shop's own extensions entry (`resources/js/admin-extensions.ts`), its stylesheet and
//! `package.json` are written once, when missing, and never overwritten.

use std::path::{Path, PathBuf};

use laravel::console::{Console, command};

use crate::admin_ui::assets::{APP_ENTRY, SHARED_MODULES};
use crate::admin_ui::frontend::{self, VENDOR_DIRECTORY};

/// What an application needs from the package, relative to both directories.
const PUBLISHED: [&str; 6] = [
    "resources/views",
    "resources/lang",
    "resources/data",
    "public/themes",
    "public/fonts",
    "storage/app/public/data-transfer/samples",
];

/// The system configuration's declaration, relative to both directories.
const CORE_CONFIG: &str = "resources/data/config/core.json";

/// The package-managed builds `--assets` replaces whole, relative to both directories.
const MANAGED_BUILDS: [&str; 1] = ["public/themes/admin/panel"];

/// Package-managed single files: (the package's file, the application's file).
const MANAGED_FILES: [(&str, &str); 2] = [
    (
        "resources/css/admin/theme.css",
        "resources/css/vendor/rusty-register/theme.css",
    ),
    (
        "stubs/admin-extensions/vite.admin-extensions.config.mjs",
        "vite.admin-extensions.config.mjs",
    ),
];

/// The shop's own files, written when missing and never overwritten.
const SHOP_FILES: [(&str, &str); 3] = [
    (
        "stubs/admin-extensions/admin-extensions.ts",
        "resources/js/admin-extensions.ts",
    ),
    (
        "stubs/admin-extensions/admin-extensions.css",
        "resources/css/admin-extensions.css",
    ),
    ("stubs/admin-extensions/package.json", "package.json"),
];

/// What versions that shipped payment methods published, and payment plugins now ship: kept
/// copies only lead the panel to show sections of methods the shop may no longer have, so the
/// command points them out and leaves them to the shop (see `docs/payment-plugins.md`).
const RETIRED_PAYMENT_FILES: [&str; 10] = [
    "resources/data/config/payment_methods.json",
    "resources/views/paypal",
    "resources/views/payu",
    "resources/views/razorpay",
    "resources/lang/payglocal",
    "resources/lang/paypal",
    "resources/lang/payu",
    "resources/lang/phonepe",
    "resources/lang/razorpay",
    "resources/lang/stripe",
];

#[derive(Default)]
struct Tally {
    copied: usize,
    kept: usize,
    replaced: Vec<String>,
    /// Kept translation files that gained the package's new keys: (file, keys added).
    merged: Vec<(String, usize)>,
}

/// Copy Rusty Register's views, translations, configuration data, built theme assets, fonts,
/// data transfer samples and add-on frontend sources into the application. Files that already
/// exist are kept unless --force is given, so an application's customised copies survive a
/// package update; --assets replaces the package-managed builds and add-on sources whole.
#[command("rusty-register:publish")]
async fn publish(
    console: &mut Console,
    /// Overwrite files the application already has
    #[arg(long)]
    force: bool,
    /// Replace the package-managed files (the admin panel's build and manifest, the extensions
    /// build configuration and theme, add-on frontend sources) with the installed versions,
    /// keeping every other file the application has
    #[arg(long)]
    assets: bool,
) -> laravel::Result<()> {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    if !package.join("resources/views").is_dir() {
        return Err(laravel::Error::msg(format!(
            "the package's files aren't at {}: run this command where the application is built",
            package.display()
        )));
    }

    let application = laravel::config().app.base_path.clone();
    let mut tally = Tally::default();

    for build in MANAGED_BUILDS {
        if assets {
            replace_directory(&package.join(build), &application.join(build), validate_panel).await?;
            tally.replaced.push(build.to_owned());
        } else {
            validate_panel(&package.join(build))?;
        }
    }

    for directory in PUBLISHED {
        let source_root = package.join(directory);
        for source in files(&source_root)? {
            let relative = source
                .strip_prefix(package)
                .map_err(|error| laravel::Error::msg(error.to_string()))?;
            if assets && MANAGED_BUILDS.iter().any(|build| relative.starts_with(build)) {
                continue;
            }
            let target = application.join(relative);
            if !force && is_translation_catalog(relative) && target.exists() {
                merge_translations(&source, &target, &mut tally).await?;
                continue;
            }
            copy(&source, &target, force, &mut tally).await?;
        }
    }

    for (source, target) in MANAGED_FILES {
        copy(
            &package.join(source),
            &application.join(target),
            force || assets,
            &mut tally,
        )
        .await?;
    }

    for frontend in frontend::registered() {
        let target = application.join(VENDOR_DIRECTORY).join(&frontend.package);
        if assets {
            replace_directory(&frontend.directory, &target, |_| Ok(())).await?;
            tally.replaced.push(format!("{VENDOR_DIRECTORY}/{}", frontend.package));
            continue;
        }
        for source in files(&frontend.directory)? {
            let relative = source
                .strip_prefix(&frontend.directory)
                .map_err(|error| laravel::Error::msg(error.to_string()))?;
            copy(&source, &target.join(relative), force, &mut tally).await?;
        }
    }

    for (source, target) in SHOP_FILES {
        copy(&package.join(source), &application.join(target), false, &mut tally).await?;
    }

    console.info(format!(
        "Published {} files, kept {} the application already had.",
        tally.copied, tally.kept
    ));
    for directory in &tally.replaced {
        console.info(format!("Replaced {directory} with the installed package's."));
    }
    for (file, added) in &tally.merged {
        console.info(format!(
            "Added {added} new translation keys to {file}, keeping the application's own lines."
        ));
    }

    let package_json = std::fs::read_to_string(application.join("package.json")).unwrap_or_default();
    if !package_json.contains("build:admin-extensions") {
        console.warn(
            "package.json has no `build:admin-extensions` script. To build add-on components, add it and the \
             build's dependencies: `npm pkg set scripts.build:admin-extensions=\"vite build --config \
             vite.admin-extensions.config.mjs\"` and `npm install --save-dev vite @vitejs/plugin-vue vue \
             tailwindcss @tailwindcss/vite`.",
        );
    }

    for retired in retired_payment_files(&application) {
        console.warn(format!(
            "{retired} was published by a version with built-in payment methods, which payment plugins \
             now provide: remove it once the shop's plugins are installed (see docs/payment-plugins.md)."
        ));
    }

    let missing = missing_settings(package, &application);
    if !missing.is_empty() {
        console.warn(format!(
            "{CORE_CONFIG} was published by an earlier version and lacks: {}. The shop runs without these \
             settings until its copy gains them; delete an uncustomised copy and publish again.",
            missing.join(", ")
        ));
    }

    for build in MANAGED_BUILDS {
        let manifest = Path::new(build).join("manifest.json");
        let ours = std::fs::read(package.join(&manifest)).ok();
        let theirs = std::fs::read(application.join(&manifest)).ok();
        if ours.is_some() && ours != theirs {
            console.warn(format!(
                "{} is not the installed package's: the panel still loads the build it names. Run \
                 `rusty-register:publish --assets` to replace the package-managed files.",
                manifest.display()
            ));
        }
    }

    Ok(())
}

/// The settings the package declares and the application's kept `config('core')` copy doesn't.
fn missing_settings(package: &Path, application: &Path) -> Vec<String> {
    let settings = |root: &Path| -> Vec<String> {
        let core = std::fs::read_to_string(root.join(CORE_CONFIG)).unwrap_or_default();
        let sections: Vec<serde_json::Value> = serde_json::from_str(&core).unwrap_or_default();
        sections
            .iter()
            .flat_map(|section| {
                let key = section["key"].as_str().unwrap_or_default();
                section["fields"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(move |field| Some(format!("{key}.{}", field["name"].as_str()?)))
            })
            .collect()
    };

    let kept = settings(application);
    settings(package)
        .into_iter()
        .filter(|setting| !kept.contains(setting))
        .collect()
}

/// The copies of retired payment files the application keeps, and the payment method sections its
/// `config('core')` copy still declares (the package's declares none: plugins add theirs at run
/// time).
fn retired_payment_files(application: &Path) -> Vec<String> {
    let mut found: Vec<String> = RETIRED_PAYMENT_FILES
        .iter()
        .filter(|path| application.join(path).exists())
        .map(|path| (*path).to_owned())
        .collect();

    let core = std::fs::read_to_string(application.join(CORE_CONFIG)).unwrap_or_default();
    if let Ok(serde_json::Value::Array(sections)) = serde_json::from_str::<serde_json::Value>(&core) {
        found.extend(
            sections
                .iter()
                .filter_map(|section| section["key"].as_str())
                .filter(|key| key.starts_with("sales.payment_methods."))
                .map(|key| format!("resources/data/config/core.json section `{key}`")),
        );
    }

    found
}

/// A translation catalogue: `resources/lang/<namespace>/<locale>.json`.
fn is_translation_catalog(relative: &Path) -> bool {
    relative.starts_with("resources/lang") && relative.extension().is_some_and(|extension| extension == "json")
}

/// Brings a translation file the application already has up to date with the package's, the way
/// Laravel layers an application's `lang/vendor` overrides over a package's own lines: every key
/// the package added since the file was published is added, and every line the application has,
/// customised or not, stays as it is. A file that parses as no JSON object is left alone.
async fn merge_translations(source: &Path, target: &Path, tally: &mut Tally) -> laravel::Result<()> {
    let ours: serde_json::Value = serde_json::from_slice(&tokio::fs::read(source).await?)
        .map_err(|error| laravel::Error::msg(format!("{}: {error}", source.display())))?;
    let Ok(mut theirs) = serde_json::from_slice::<serde_json::Value>(&tokio::fs::read(target).await?) else {
        tally.kept += 1;
        return Ok(());
    };
    let added = add_missing(&mut theirs, &ours);
    if added == 0 {
        tally.kept += 1;
        return Ok(());
    }

    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    serde::Serialize::serialize(&theirs, &mut serializer).map_err(|error| laravel::Error::msg(error.to_string()))?;
    out.push(b'\n');
    tokio::fs::write(target, out).await?;
    tally.kept += 1;
    tally.merged.push((target.display().to_string(), added));
    Ok(())
}

/// Adds the keys of `ours` that `theirs` lacks, at any depth, and counts the lines added. A key
/// `theirs` has keeps its value, even where `ours` has an object and `theirs` a line.
fn add_missing(theirs: &mut serde_json::Value, ours: &serde_json::Value) -> usize {
    let (Some(theirs), Some(ours)) = (theirs.as_object_mut(), ours.as_object()) else {
        return 0;
    };
    let mut added = 0;
    for (key, value) in ours {
        match theirs.get_mut(key) {
            Some(existing) => added += add_missing(existing, value),
            None => {
                added += count_lines(value);
                theirs.insert(key.clone(), value.clone());
            }
        }
    }
    added
}

fn count_lines(value: &serde_json::Value) -> usize {
    value
        .as_object()
        .map_or(1, |object| object.values().map(count_lines).sum())
}

async fn copy(source: &Path, target: &Path, overwrite: bool, tally: &mut Tally) -> laravel::Result<()> {
    if target.exists() && !overwrite {
        tally.kept += 1;
        return Ok(());
    }
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::copy(source, target).await?;
    tally.copied += 1;
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chunk {
    file: String,
    #[serde(default)]
    css: Vec<String>,
    #[serde(default)]
    assets: Vec<String>,
    #[serde(default)]
    imports: Vec<String>,
    #[serde(default)]
    dynamic_imports: Vec<String>,
}

fn validate_panel(directory: &Path) -> laravel::Result<()> {
    let path = directory.join("manifest.json");
    let raw = std::fs::read(&path).map_err(|error| laravel::Error::msg(format!("{}: {error}", path.display())))?;
    let manifest: std::collections::BTreeMap<String, Chunk> = serde_json::from_slice(&raw)?;
    for entry in std::iter::once(APP_ENTRY).chain(SHARED_MODULES.iter().map(|(_, entry)| *entry)) {
        if !manifest.contains_key(entry) {
            return Err(laravel::Error::msg(format!("Panel manifest is missing entry {entry}")));
        }
    }
    for (name, chunk) in &manifest {
        for import in chunk.imports.iter().chain(&chunk.dynamic_imports) {
            if !manifest.contains_key(import) {
                return Err(laravel::Error::msg(format!("Missing import {import} in {name}")));
            }
        }
        for file in std::iter::once(&chunk.file).chain(&chunk.css).chain(&chunk.assets) {
            if !Path::new(file)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
                || !directory
                    .join(file)
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.len() > 0)
            {
                return Err(laravel::Error::msg(format!(
                    "Missing or invalid panel asset {file} in {name}"
                )));
            }
        }
    }
    Ok(())
}

async fn replace_directory(
    source: &Path,
    target: &Path,
    validate: impl FnOnce(&Path) -> laravel::Result<()>,
) -> laravel::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| laravel::Error::msg(format!("{} has no parent directory", target.display())))?;
    tokio::fs::create_dir_all(parent).await?;
    let name = target
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| laravel::Error::msg(format!("{} has no name", target.display())))?;
    let lock = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(parent.join(format!(".{name}.publish.lock")))?;
    lock.try_lock()
        .map_err(|error| laravel::Error::msg(format!("Cannot lock {}: {error}", target.display())))?;
    let retired = parent.join(format!(".{name}.replaced"));
    if retired.exists() {
        if target.exists() {
            tokio::fs::remove_dir_all(&retired).await?;
        } else {
            tokio::fs::rename(&retired, target).await?;
        }
    }

    let inputs = files(source)?;
    if inputs.is_empty() {
        return Err(laravel::Error::msg(format!(
            "No files to publish in {}",
            source.display()
        )));
    }
    let staging = tempfile::Builder::new().prefix(".publishing-").tempdir_in(parent)?;
    for file in inputs {
        let relative = file
            .strip_prefix(source)
            .map_err(|error| laravel::Error::msg(error.to_string()))?;
        let to = staging.path().join(relative);
        if let Some(parent) = to.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::copy(&file, &to).await?;
    }
    validate(staging.path())?;
    if target.exists() {
        tokio::fs::rename(target, &retired).await?;
    }
    if let Err(error) = tokio::fs::rename(staging.path(), target).await {
        if retired.exists() {
            tokio::fs::rename(&retired, target).await?;
        }
        return Err(error.into());
    }
    if retired.exists() {
        tokio::fs::remove_dir_all(&retired).await?;
    }
    Ok(())
}

fn files(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    if !directory.is_dir() {
        return Ok(found);
    }
    let mut pending = vec![directory.to_path_buf()];

    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }

    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::add_missing;

    #[tokio::test]
    async fn incomplete_build_preserves_the_installed_panel_until_a_valid_update() -> laravel::Result<()> {
        use super::{APP_ENTRY, SHARED_MODULES, replace_directory, validate_panel};
        use std::fs;

        let root = tempfile::tempdir()?;
        let source = root.path().join("package");
        let target = root.path().join("panel");
        fs::create_dir(&target)?;
        fs::write(target.join("manifest.json"), "previous build")?;
        assert!(replace_directory(&source, &target, validate_panel).await.is_err());
        fs::create_dir(&source)?;
        let mut manifest = serde_json::Map::new();
        for entry in std::iter::once(APP_ENTRY).chain(SHARED_MODULES.iter().map(|(_, entry)| *entry)) {
            manifest.insert(entry.into(), json!({"file":"entry.js","css":["panel.css"]}));
        }
        fs::write(source.join("manifest.json"), serde_json::to_vec(&manifest)?)?;
        fs::write(source.join("entry.js"), "app()")?;
        assert!(replace_directory(&source, &target, validate_panel).await.is_err());
        assert_eq!(fs::read_to_string(target.join("manifest.json"))?, "previous build");
        fs::write(source.join("panel.css"), "body{}")?;
        replace_directory(&source, &target, validate_panel).await?;
        validate_panel(&target)
    }

    #[test]
    fn adds_the_packages_new_lines_and_keeps_the_applications_own() {
        let mut theirs = json!({ "app": { "title": "Our imports", "kept": "Only ours" } });
        let ours = json!({ "app": { "title": "Imports", "a11y": { "menu": "Menu", "skip": "Skip" } }, "new": "New" });

        assert_eq!(add_missing(&mut theirs, &ours), 3);
        assert_eq!(
            theirs,
            json!({
                "app": { "title": "Our imports", "kept": "Only ours", "a11y": { "menu": "Menu", "skip": "Skip" } },
                "new": "New",
            })
        );
        assert_eq!(add_missing(&mut theirs, &ours), 0);
    }

    #[test]
    fn points_out_the_retired_payment_files_an_application_kept() -> std::io::Result<()> {
        use super::retired_payment_files;
        use std::fs;

        let root = tempfile::tempdir()?;
        let config = root.path().join("resources/data/config");
        fs::create_dir_all(&config)?;
        fs::create_dir_all(root.path().join("resources/views/shop"))?;
        fs::write(
            config.join("core.json"),
            json!([{ "key": "sales.payment_methods" }, { "key": "sales.carriers.free" }]).to_string(),
        )?;
        assert!(retired_payment_files(root.path()).is_empty());

        fs::create_dir_all(root.path().join("resources/views/paypal"))?;
        fs::write(config.join("payment_methods.json"), "{}")?;
        fs::write(
            config.join("core.json"),
            json!([{ "key": "sales.payment_methods" }, { "key": "sales.payment_methods.cashondelivery" }]).to_string(),
        )?;
        assert_eq!(
            retired_payment_files(root.path()),
            [
                "resources/data/config/payment_methods.json",
                "resources/views/paypal",
                "resources/data/config/core.json section `sales.payment_methods.cashondelivery`",
            ]
        );
        Ok(())
    }

    #[test]
    fn keeps_a_line_the_package_has_since_turned_into_a_group() {
        let mut theirs = json!({ "status": "Status" });

        assert_eq!(add_missing(&mut theirs, &json!({ "status": { "open": "Open" } })), 0);
        assert_eq!(theirs, json!({ "status": "Status" }));
    }
}
