//! Port of `tests/Unit/IconTest.php`.
//!
//! A PHP package's `src` is spread over several places here, so each package's sources are:
//!
//! - its stylesheet, `resources/themes/<panel>/assets/css/app.css`;
//! - its views, the MiniJinja templates under `resources/views/<panel>` (the `.blade.php` files),
//!   and for the admin panel its Inertia screens, `resources/js/admin` and `resources/js/pages/Admin`,
//!   whose stylesheet is `resources/css/admin/app.css`;
//! - its scripts, `resources/themes/<panel>/assets/js` (the `src/Resources/assets/js` files);
//! - its translations, `resources/lang/<panel>` (the `src/Resources/lang` files);
//! - its Rust code: every `.rs` file under `src/` with a `<panel>` directory in its path (its
//!   controllers, data grids and helpers);
//! - its configuration, as dumped to `resources/data/config`: the Admin package's `menu.admin` and
//!   `command_palette`, the Shop package's `menu.customer`.
//!
//! Seeders live under `database/seeders`, outside every package's sources, as PHP leaves out
//! `/Database/Seeders/`. The JSON of a dumped PHP array writes `'key' =>` as `"key":`, so a
//! double-quoted name followed by `:` in JSON is the setting PHP leaves out, not an icon. The Rust
//! `regex` crate has no look-ahead, so those exclusions check the text after each match.

use std::path::{Path, PathBuf};

use laravel::testing::prelude::*;
use laravel::validation::regex::Regex;
use serde_json::Value;

/// A package's panel: the directory its views, assets and translations live under.
fn panel(package: &str) -> &'static str {
    match package {
        "Admin" => "admin",
        "Shop" => "shop",
        "Installer" => "installer",
        _ => panic!("unknown package {package}"),
    }
}

/// The repository root, resolved from this crate rather than the application.
fn icon_base_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Return the stylesheet of the given package. The admin panel's is the Inertia panel's own,
/// `resources/css/admin/app.css`, which the panel's Vite build compiles.
fn icon_stylesheet(package: &str) -> String {
    let path = match package {
        "Admin" => "resources/css/admin/app.css".to_owned(),
        _ => format!("resources/themes/{}/assets/css/app.css", panel(package)),
    };
    read(&icon_base_path(&path))
}

fn unique(items: Vec<String>) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    unique
}

/// `array_diff($items, ...$others)`.
fn diff(items: &[String], others: &[&[String]]) -> Vec<String> {
    items
        .iter()
        .filter(|item| !others.iter().any(|other| other.contains(item)))
        .cloned()
        .collect()
}

/// Return every icon the stylesheet declares, whether as a theme token or its own utility.
fn declared_icons(package: &str) -> Vec<String> {
    let css = icon_stylesheet(package);

    let tokens = Regex::new(r"--(icon-[A-Za-z0-9-]+)\s*:").expect("the pattern compiles");
    let utilities = Regex::new(r"@utility (icon-[A-Za-z0-9-]+)\s*\{").expect("the pattern compiles");

    unique(
        tokens
            .captures_iter(&css)
            .chain(utilities.captures_iter(&css))
            .map(|captures| captures[1].to_owned())
            .collect(),
    )
}

/// Return the icons the stylesheet safelists, which another package's view or seeded content names
/// from outside the scanned root, so they need no reference in the package itself.
fn safelisted_icons(package: &str) -> Vec<String> {
    let pattern = Regex::new(r#"@source inline\("\{([^}]*)\}"\);"#).expect("the pattern compiles");

    match pattern.captures(&icon_stylesheet(package)) {
        Some(captures) => captures[1].split(',').map(str::to_owned).collect(),
        None => Vec::new(),
    }
}

/// Every file under `dir` with one of the given extensions.
fn files_under(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut files = Vec::new();

    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };

    for entry in entries.flatten() {
        let path = entry.path();

        if path.is_dir() {
            files.extend(files_under(&path, extensions));
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.contains(&extension))
        {
            files.push(path);
        }
    }

    files
}

/// Return the icons named by the class attributes of a source, with variants and the important marker
/// stripped, so `peer-checked:icon-checked` counts as `icon-checked`. A MiniJinja expression in
/// the attribute quotes its strings with `"` where Blade's PHP used `'`, so `{{ ... }}` and
/// `{% ... %}` blocks are taken whole rather than ending the attribute.
fn icons_in_class_attributes(contents: &str) -> Vec<String> {
    let attributes = Regex::new(r#"class="((?:\{\{.*?\}\}|\{%.*?%\}|[^"])*)""#).expect("the pattern compiles");
    let names = Regex::new(r"(?:[a-z0-9-]+:)*(icon-[A-Za-z0-9-]+)!?").expect("the pattern compiles");

    let mut icons = Vec::new();

    for attribute in attributes.captures_iter(contents) {
        icons.extend(
            names
                .captures_iter(&attribute[1])
                .map(|captures| captures[1].to_owned()),
        );
    }

    icons
}

/// Whether the text after a match starts, past any whitespace, with `marker`.
fn followed_by(contents: &str, end: usize, marker: &str) -> bool {
    contents[end..].trim_start().starts_with(marker)
}

/// Return the icons a source names as bare quoted strings, as menus, datagrids and scripts do,
/// leaving out an array key such as `'icon-class' => 'promotion-icon'` (`"icon-class": ...` in the
/// JSON of a dumped array), which names a setting.
fn icons_in_quoted_strings(contents: &str, json: bool) -> Vec<String> {
    let single_quoted = Regex::new(r"'(icon-[A-Za-z0-9-]+)'").expect("the pattern compiles");
    let double_quoted = Regex::new(r#""(icon-[A-Za-z0-9-]+)""#).expect("the pattern compiles");

    let mut icons: Vec<String> = single_quoted
        .captures_iter(contents)
        .filter(|captures| !followed_by(contents, captures.get(0).map_or(0, |found| found.end()), "=>"))
        .map(|captures| captures[1].to_owned())
        .collect();

    icons.extend(
        double_quoted
            .captures_iter(contents)
            .filter(|captures| !json || !followed_by(contents, captures.get(0).map_or(0, |found| found.end()), ":"))
            .map(|captures| captures[1].to_owned()),
    );

    icons
}

/// The configuration the package declares, as dumped.
fn package_configuration(package: &str) -> Vec<Value> {
    let config = |file: &str| -> Value {
        serde_json::from_str(&read(&icon_base_path(&format!("resources/data/config/{file}.json"))))
            .unwrap_or_else(|error| panic!("{file}.json: {error}"))
    };

    match package {
        "Admin" => vec![config("menu")["admin"].clone(), config("command_palette")],
        "Shop" => vec![config("menu")["customer"].clone()],
        _ => Vec::new(),
    }
}

/// The package's Rust sources: every `.rs` file under `src/` with the panel's directory in its path.
fn package_rust_sources(package: &str) -> Vec<PathBuf> {
    let src = icon_base_path("src");

    files_under(&src, &["rs"])
        .into_iter()
        .filter(|file| {
            file.strip_prefix(&src).is_ok_and(|relative| {
                relative
                    .components()
                    .any(|component| component.as_os_str() == panel(package))
            })
        })
        .collect()
}

/// Return every icon named anywhere in the package, whether in a class attribute or a quoted string.
fn referenced_icons(package: &str) -> Vec<String> {
    let panel = panel(package);

    let mut referenced = Vec::new();

    let mut sources = files_under(&icon_base_path(&format!("resources/views/{panel}")), &["html"]);
    sources.extend(files_under(
        &icon_base_path(&format!("resources/themes/{panel}/assets/js")),
        &["js"],
    ));
    if package == "Admin" {
        // The panel's screens: Vue pages and components, and their scripts.
        for directory in ["resources/js/admin", "resources/js/pages/Admin"] {
            sources.extend(files_under(&icon_base_path(directory), &["vue", "ts", "js"]));
        }
    }
    sources.extend(package_rust_sources(package));

    for file in sources {
        let contents = read(&file);

        referenced.extend(icons_in_class_attributes(&contents));
        referenced.extend(icons_in_quoted_strings(&contents, false));
    }

    let mut json_sources: Vec<String> = files_under(&icon_base_path(&format!("resources/lang/{panel}")), &["json"])
        .iter()
        .map(|file| read(file))
        .collect();
    json_sources.extend(package_configuration(package).iter().map(Value::to_string));

    for contents in json_sources {
        referenced.extend(icons_in_class_attributes(&contents));
        referenced.extend(icons_in_quoted_strings(&contents, true));
    }

    unique(referenced)
}

// ============================================================================
// Icon Fonts
// ============================================================================

fn declares_every_icon_the_package_uses(package: &str) {
    let undeclared = diff(&referenced_icons(package), &[&declared_icons(package)]);

    assert!(
        undeclared.is_empty(),
        "These icons are used but never declared, so they render blank: {}",
        undeclared.join(", ")
    );
}

#[laravel::test]
async fn should_declare_every_icon_the_package_uses__dataset_admin(_app: Application) {
    declares_every_icon_the_package_uses("Admin");
}

#[laravel::test]
async fn should_declare_every_icon_the_package_uses__dataset_shop(_app: Application) {
    declares_every_icon_the_package_uses("Shop");
}

#[laravel::test]
async fn should_declare_every_icon_the_package_uses__dataset_installer(_app: Application) {
    declares_every_icon_the_package_uses("Installer");
}

fn uses_every_icon_the_package_declares(package: &str) {
    let unused = diff(
        &declared_icons(package),
        &[&referenced_icons(package), &safelisted_icons(package)],
    );

    assert!(
        unused.is_empty(),
        "These icons are declared but used nowhere, so they ship as dead CSS: {}",
        unused.join(", ")
    );
}

#[laravel::test]
async fn should_use_every_icon_the_package_declares__dataset_admin(_app: Application) {
    uses_every_icon_the_package_declares("Admin");
}

#[laravel::test]
async fn should_use_every_icon_the_package_declares__dataset_shop(_app: Application) {
    uses_every_icon_the_package_declares("Shop");
}

#[laravel::test]
async fn should_use_every_icon_the_package_declares__dataset_installer(_app: Application) {
    uses_every_icon_the_package_declares("Installer");
}

fn declares_every_icon_it_safelists(package: &str) {
    let undeclared = diff(&safelisted_icons(package), &[&declared_icons(package)]);

    assert!(
        undeclared.is_empty(),
        "These icons are safelisted but never declared: {}",
        undeclared.join(", ")
    );
}

#[laravel::test]
async fn should_declare_every_icon_it_safelists__dataset_admin(_app: Application) {
    declares_every_icon_it_safelists("Admin");
}

#[laravel::test]
async fn should_declare_every_icon_it_safelists__dataset_shop(_app: Application) {
    declares_every_icon_it_safelists("Shop");
}

#[laravel::test]
async fn should_declare_every_icon_it_safelists__dataset_installer(_app: Application) {
    declares_every_icon_it_safelists("Installer");
}

fn names_no_icon_with_a_numeric_suffix(package: &str) {
    let suffix = Regex::new(r"-\d+$").expect("the pattern compiles");

    let suffixed: Vec<String> = declared_icons(package)
        .into_iter()
        .filter(|icon| suffix.is_match(icon))
        .collect();

    assert!(
        suffixed.is_empty(),
        "An icon should be named for what it depicts, not numbered: {}",
        suffixed.join(", ")
    );
}

#[laravel::test]
async fn should_name_no_icon_with_a_numeric_suffix__dataset_admin(_app: Application) {
    names_no_icon_with_a_numeric_suffix("Admin");
}

#[laravel::test]
async fn should_name_no_icon_with_a_numeric_suffix__dataset_shop(_app: Application) {
    names_no_icon_with_a_numeric_suffix("Shop");
}

#[laravel::test]
async fn should_name_no_icon_with_a_numeric_suffix__dataset_installer(_app: Application) {
    names_no_icon_with_a_numeric_suffix("Installer");
}
