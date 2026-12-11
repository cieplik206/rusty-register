//! The Vue sources add-on packages ship for the shop's extensions bundle.
//!
//! A section rendered by a Vue component ([`Section::component`](super::sections::Section::component))
//! needs that component compiled into the shop's extensions bundle. An add-on keeps the component's
//! source in its crate and registers the directory from its service provider:
//!
//! ```no_run
//! # fn register(app: &mut laravel::container::Registrar) {
//! rusty_register::admin_ui::frontend::register(app, "acme-notes", concat!(env!("CARGO_MANIFEST_DIR"), "/frontend"));
//! # }
//! ```
//!
//! `rusty-register:publish` copies every registered directory to
//! `resources/js/vendor/<package>/` in the application, where the shop's extensions entry
//! (`resources/js/admin-extensions.ts`) imports it:
//!
//! ```ts
//! import { registerSectionComponents } from '@rusty-register/admin'
//! import notes from './vendor/acme-notes'
//!
//! registerSectionComponents(notes)
//! ```
//!
//! The copies under `resources/js/vendor` belong to their packages: `rusty-register:publish
//! --assets` replaces them with the installed versions. The shop changes its own entry, never
//! the copies, and never a core screen.

use std::path::PathBuf;
use std::sync::{PoisonError, RwLock};

use laravel::container::Registrar;

/// Where add-on sources are published, relative to the application.
pub const VENDOR_DIRECTORY: &str = "resources/js/vendor";

/// An add-on's frontend sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frontend {
    /// The add-on's name, the directory under [`VENDOR_DIRECTORY`] it is published to.
    pub package: String,
    /// The directory of the sources, on the machine that builds the application.
    pub directory: PathBuf,
}

/// The registered add-on sources, kept in the application's `config`.
#[derive(Debug, Default)]
pub struct Frontends(RwLock<Vec<Frontend>>);

impl Frontends {
    /// Adds an add-on's sources.
    ///
    /// # Panics
    ///
    /// When `package` isn't a plain lowercase name (`acme-notes`) or is already registered.
    pub fn add(&self, package: &str, directory: impl Into<PathBuf>) {
        assert!(
            !package.is_empty()
                && package
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'),
            "`{package}` isn't an add-on frontend name: use lowercase letters, digits, `-` and `_`"
        );
        let mut frontends = self.0.write().unwrap_or_else(PoisonError::into_inner);
        assert!(
            !frontends.iter().any(|frontend| frontend.package == package),
            "the add-on frontend `{package}` is registered twice"
        );
        frontends.push(Frontend {
            package: package.to_owned(),
            directory: directory.into(),
        });
        frontends.sort_by(|a, b| a.package.cmp(&b.package));
    }

    /// The registered sources, by package name.
    pub fn all(&self) -> Vec<Frontend> {
        self.0.read().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

/// Registers an add-on's frontend sources, to be published to
/// `resources/js/vendor/<package>/`. Call it from the add-on's service provider's `register`.
///
/// # Panics
///
/// When the core's service provider isn't registered, `package` isn't a plain lowercase name,
/// or it is already registered.
pub fn register(app: &Registrar, package: &str, directory: impl Into<PathBuf>) {
    app.config()
        .get::<Frontends>()
        .expect("RustyRegisterServiceProvider sets up the add-on frontends")
        .add(package, directory);
}

/// The add-on sources registered in the current application.
#[must_use]
pub fn registered() -> Vec<Frontend> {
    laravel::config()
        .get::<Frontends>()
        .map(Frontends::all)
        .unwrap_or_default()
}
