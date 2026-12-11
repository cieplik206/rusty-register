//! The panel's built assets: the core bundle in `public/themes/admin/panel`, which
//! `rusty-register:publish` delivers, and the shop's optional extensions bundle in
//! `public/themes/admin/extensions`, which the shop builds from its own Vite entry.
//!
//! Both are read from their Vite manifests, so the root view links the hashed files the build
//! wrote and nothing else: no Vite server, no CDN.

use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use serde_json::{Map, Value};

/// Where the core bundle is served from, under `public/`.
pub const PANEL_BUILD: &str = "themes/admin/panel";

/// Where the shop's extensions bundle is served from, under `public/`.
pub const EXTENSIONS_BUILD: &str = "themes/admin/extensions";

/// The core bundle's entry.
pub const APP_ENTRY: &str = "resources/js/admin/app.ts";

/// The shop's extensions entry: the file that registers add-on components by key.
pub const EXTENSIONS_ENTRY: &str = "resources/js/admin-extensions.ts";

/// The modules the core bundle shares with the extensions bundle, by the bare specifier an
/// extension imports them with. The import map points each at the core's own chunk, so an
/// extension runs on the same Vue, Inertia and SDK instances as the panel.
pub const SHARED_MODULES: &[(&str, &str)] = &[
    ("vue", "resources/js/admin/shared/vue.ts"),
    ("@inertiajs/vue3", "resources/js/admin/shared/inertia.ts"),
    ("@rusty-register/admin", "resources/js/admin/sdk/index.ts"),
];

/// A Vite manifest, read fresh: the files are small and a republish replaces them in place.
pub struct Manifest {
    build: &'static str,
    entries: Map<String, Value>,
    raw: String,
}

impl Manifest {
    /// The manifest of a build directory under `public/`, if the build is there.
    pub fn read(build: &'static str) -> Option<Self> {
        let path = public_path().join(build).join("manifest.json");
        let raw = std::fs::read_to_string(path).ok()?;
        let entries = serde_json::from_str(&raw).ok()?;
        Some(Self { build, entries, raw })
    }

    fn url(&self, file: &str) -> String {
        crate::support::theme::asset_url(&format!("{}/{file}", self.build))
    }

    /// The public URL of an entry's JavaScript file.
    pub fn entry_url(&self, entry: &str) -> Option<String> {
        let file = self.entries.get(entry)?.get("file")?.as_str()?;
        Some(self.url(file))
    }

    /// The stylesheets and the imported chunks of an entry, followed recursively.
    fn collect(&self, entry: &str, css: &mut Vec<String>, chunks: &mut Vec<String>) {
        let Some(chunk) = self.entries.get(entry) else {
            return;
        };
        for file in chunk["css"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let url = self.url(file);
            if !css.contains(&url) {
                css.push(url);
            }
        }
        for import in chunk["imports"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some(file) = self.entries.get(import).and_then(|chunk| chunk["file"].as_str()) {
                let url = self.url(file);
                if !chunks.contains(&url) {
                    chunks.push(url);
                    self.collect(import, css, chunks);
                }
            }
        }
    }
}

fn public_path() -> PathBuf {
    laravel::config().app.base_path.join("public")
}

/// The asset version Inertia compares on every visit: a hash of both manifests, so publishing a
/// new core build or rebuilding the shop's extensions reloads open panels.
pub fn version() -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for build in [PANEL_BUILD, EXTENSIONS_BUILD] {
        Manifest::read(build).map(|manifest| manifest.raw).hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// The `<head>` tags that load the panel: the import map, stylesheets, module preloads, the
/// extensions bundle (when the shop built one) and the core entry, in that order. The
/// extensions entry runs before the core entry, so its components are registered by the time
/// the first page renders.
pub fn head_tags() -> laravel::Result<String> {
    let panel = Manifest::read(PANEL_BUILD).ok_or_else(|| {
        laravel::Error::msg(format!(
            "The admin panel's assets are missing: public/{PANEL_BUILD}/manifest.json. Run `rusty-register:publish` \
             (or `npm run build:admin` in a checkout of the core)."
        ))
    })?;

    let mut imports = BTreeMap::new();
    for (specifier, entry) in SHARED_MODULES {
        if let Some(url) = panel.entry_url(entry) {
            imports.insert((*specifier).to_owned(), url);
        }
    }

    let mut css = Vec::new();
    let mut chunks = Vec::new();
    panel.collect(APP_ENTRY, &mut css, &mut chunks);
    let app = panel
        .entry_url(APP_ENTRY)
        .ok_or_else(|| laravel::Error::msg(format!("{APP_ENTRY} is missing from the admin panel's manifest")))?;

    let extensions = Manifest::read(EXTENSIONS_BUILD);
    let mut extension_scripts = Vec::new();
    if let Some(extensions) = &extensions {
        let mut ext_chunks = Vec::new();
        extensions.collect(EXTENSIONS_ENTRY, &mut css, &mut ext_chunks);
        if let Some(url) = extensions.entry_url(EXTENSIONS_ENTRY) {
            extension_scripts.push(url);
        }
    }

    let import_map = serde_json::json!({ "imports": imports });
    let mut html = format!(
        "<script type=\"importmap\">{}</script>\n",
        escape_script(&import_map.to_string())
    );
    for url in &css {
        html.push_str(&format!("<link rel=\"stylesheet\" href=\"{}\">\n", attr(url)));
    }
    for url in &chunks {
        html.push_str(&format!("<link rel=\"modulepreload\" href=\"{}\">\n", attr(url)));
    }
    for url in &extension_scripts {
        html.push_str(&format!(
            "<script type=\"module\" src=\"{}\" data-admin-extensions></script>\n",
            attr(url)
        ));
    }
    html.push_str(&format!("<script type=\"module\" src=\"{}\"></script>\n", attr(&app)));
    Ok(html)
}

/// Escapes a value for a double-quoted attribute.
pub fn attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escapes text for an HTML text node.
pub fn text(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Keeps JSON inside a `<script>` element from closing it.
pub fn escape_script(json: &str) -> String {
    json.replace("</", "<\\/")
}
