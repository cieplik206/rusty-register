//! Port of `packages/Webkul/ImageCache/src/TemplateRegistry.php`: the templates the core and each
//! storefront theme register, checked once per configured set.

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

use super::{InvalidTemplate, TemplateValue};
use crate::support::core::{self, config};

/// Template names mapped to their class names, in the order PHP's array keeps them.
pub type Templates = Vec<(String, String)>;

/// `TemplateRegistry::NAME_PATTERN`: the characters a template name may use, since it becomes a
/// url segment and an array key.
fn is_usable_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

/// The template registry (`Webkul\ImageCache\TemplateRegistry`). The package's own is
/// [`PackageTemplateRegistry`]; a subclass overriding the protected `isValid` implements this trait
/// and overrides [`TemplateRegistry::is_valid`].
pub trait TemplateRegistry: Any + Send + Sync {
    /// `$checked`: the template sets already checked, each beside the configured value it was
    /// checked from.
    fn checked(&self) -> &CheckedSets;

    /// `isValid($themeCode, $name, $template)`: whether a template entry of a theme, or of the core
    /// when no theme is given, has a usable name and a class the image cache can apply, reporting
    /// it otherwise.
    fn is_valid(&self, theme_code: Option<&str>, name: &str, template: &TemplateValue) -> bool {
        is_valid_template(theme_code, name, template)
    }

    /// `core()`: the package's own templates, overridden and extended by the valid ones configured
    /// under `imagecache.templates`, reporting any other.
    fn core(&self) -> Templates {
        let defaults = defaults();

        let Some(configured) = configured_templates("imagecache.templates") else {
            return defaults;
        };

        self.checked().once("core", configured, |configured| {
            let valid = configured
                .iter()
                .filter(|(name, template)| self.is_valid(None, name, template))
                .filter_map(|(name, template)| Some((name.clone(), class_of(template)?)))
                .collect();

            array_replace(defaults, valid)
        })
    }

    /// `theme($themeCode)`: the valid templates a theme registers under
    /// `customize.image_cache.templates`.
    fn theme(&self, theme_code: Option<&str>) -> Templates {
        let Some(theme_code) = theme_code.filter(|theme_code| !theme_code.is_empty()) else {
            return Templates::new();
        };

        let Some(declared) = configured_templates(&format!("themes.shop.{theme_code}.customize.image_cache.templates"))
        else {
            return Templates::new();
        };

        self.checked()
            .once(&format!("theme:{theme_code}"), declared, |declared| {
                declared
                    .iter()
                    .filter(|(name, template)| self.is_valid(Some(theme_code), name, template))
                    .filter_map(|(name, template)| Some((name.clone(), class_of(template)?)))
                    .collect()
            })
    }

    /// `all($themeCode)`: the core templates, overridden and extended by the theme's own.
    fn all(&self, theme_code: Option<&str>) -> Templates {
        array_replace(self.core(), self.theme(theme_code))
    }

    /// `find($name, $themeCode)`: the class registered under a name for a theme.
    fn find(&self, name: &str, theme_code: Option<&str>) -> Option<String> {
        self.all(theme_code)
            .into_iter()
            .find(|(registered, _)| registered == name)
            .map(|(_, class)| class)
    }

    /// `has($name, $themeCode)`.
    fn has(&self, name: &str, theme_code: Option<&str>) -> bool {
        self.find(name, theme_code).is_some()
    }

    /// `listed($themeCode, $key)`: the distinct templates a theme lists under a key of
    /// `customize.image_cache`, keeping only the names it can resolve and reporting the rest.
    fn listed(&self, theme_code: Option<&str>, key: &str) -> Vec<String> {
        let Some(theme_code) = theme_code.filter(|theme_code| !theme_code.is_empty()) else {
            return Vec::new();
        };

        let declared: Vec<Value> = match config::get(&format!("themes.shop.{theme_code}.customize.image_cache.{key}")) {
            Some(Value::Array(items)) => items.clone(),
            Some(Value::Object(map)) => map.values().cloned().collect(),
            _ => return Vec::new(),
        };

        let templates = self.all(Some(theme_code));

        let mut listed: Vec<String> = Vec::new();

        for name in declared {
            let resolvable = match &name {
                Value::String(name) => templates.iter().any(|(registered, _)| registered == name),
                _ => false,
            };

            if !resolvable {
                let shown = match &name {
                    Value::String(name) => name.clone(),
                    other => debug_type(other).to_owned(),
                };

                super::report_throttled(InvalidTemplate::new(
                    Some(theme_code),
                    &shown,
                    &format!("it is listed under {key} but is not a registered template"),
                ));

                continue;
            }

            if let Value::String(name) = name
                && !listed.contains(&name)
            {
                listed.push(name);
            }
        }

        listed
    }

    /// `placeholderUrl($themeCode, $template)`: the url of the placeholder a theme ships in its Vite
    /// build for a template, or `None`, reporting one its build cannot resolve.
    fn placeholder_url(&self, theme_code: Option<&str>, template: &str) -> Option<String> {
        let theme_code = theme_code.filter(|theme_code| !theme_code.is_empty())?;

        let path = config::get(&format!(
            "themes.shop.{theme_code}.customize.image_cache.placeholders.{template}"
        ))
        .filter(|path| !path.is_null())?;

        if let Value::String(path) = path
            && !path.trim().is_empty()
            && let Some(url) = theme_asset_url(theme_code, path)
        {
            return Some(url);
        }

        let given = match path {
            Value::String(path) => path.clone(),
            other => debug_type(other).to_owned(),
        };

        super::report_throttled(InvalidTemplate::new(
            Some(theme_code),
            template,
            &format!("its placeholder must be the path of an image in the theme Vite build; [{given}] given"),
        ));

        None
    }

    /// `pinnedTheme()`: the installed theme the request's images are pinned to.
    fn pinned_theme(&self) -> Option<String> {
        laravel::context::get_hidden::<Option<String>>(super::PINNED_THEME)
            .flatten()
            .filter(|theme_code| is_installed(theme_code))
    }

    /// `currentTheme()`: the pinned theme, else the channel's installed theme, else the default
    /// storefront theme, or none for an admin request.
    fn current_theme(&self) -> Option<String> {
        let core = core::try_current();

        if core.as_ref().is_some_and(|core| core.is_admin_request()) {
            return None;
        }

        if let Some(pinned) = self.pinned_theme() {
            return Some(pinned);
        }

        let channel_theme = core
            .as_ref()
            .and_then(|core| core.current_channel().and_then(|channel| channel.theme.clone()))
            .filter(|theme_code| !theme_code.is_empty() && is_installed(theme_code));

        if channel_theme.is_some() {
            return channel_theme;
        }

        config::get("themes.shop-default")
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// `qualify($template)`: the url segment of a template, naming the pinned theme.
    fn qualify(&self, template: &str) -> String {
        match self.pinned_theme() {
            Some(theme_code) if !super::RESERVED.contains(&template.to_lowercase().as_str()) => {
                format!("{template}{}{theme_code}", super::THEME_SEPARATOR)
            }
            _ => template.to_owned(),
        }
    }

    /// `resolve($segment)`: the template name and theme a url segment asks for.
    fn resolve(&self, segment: &str) -> (String, Option<String>) {
        match segment.split_once(super::THEME_SEPARATOR) {
            Some((name, theme_code)) if is_installed(theme_code) => (name.to_owned(), Some(theme_code.to_owned())),
            _ => (segment.to_owned(), self.current_theme()),
        }
    }
}

/// A template set as configuration holds it, entry by entry.
pub type ConfiguredTemplates = Vec<(String, TemplateValue)>;

/// `$checked`: each template set checked, keyed as `core` or `theme:{code}`, beside the configured
/// value it was checked from and what the check kept.
#[derive(Default)]
pub struct CheckedSets(pub Mutex<HashMap<String, (ConfiguredTemplates, Templates)>>);

impl CheckedSets {
    /// `checkedOnce($key, $configured, $check)`: checks a configured set only when it differs from
    /// the value it was last checked from, returning what that check kept.
    fn once(
        &self,
        key: &str,
        configured: ConfiguredTemplates,
        check: impl FnOnce(&ConfiguredTemplates) -> Templates,
    ) -> Templates {
        {
            let checked = self.0.lock().unwrap_or_else(PoisonError::into_inner);

            if let Some((previous, templates)) = checked.get(key)
                && same_templates(previous, &configured)
            {
                return templates.clone();
            }
        }

        let templates = check(&configured);

        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), (configured, templates.clone()));

        templates
    }
}

/// The package's template registry, scoped to a request.
#[derive(Default)]
pub struct PackageTemplateRegistry {
    checked: CheckedSets,
}

impl TemplateRegistry for PackageTemplateRegistry {
    fn checked(&self) -> &CheckedSets {
        &self.checked
    }
}

/// The package's `TemplateRegistry::isValid`, which a subclass calls as `parent::isValid`.
pub fn is_valid_template(theme_code: Option<&str>, name: &str, template: &TemplateValue) -> bool {
    if is_string_key(name)
        && is_usable_name(name)
        && !super::RESERVED.contains(&name.to_lowercase().as_str())
        && let TemplateValue::Class(class) = template
        && super::class_exists(class)
    {
        return true;
    }

    let given = match template {
        TemplateValue::Class(class) => class.clone(),
        TemplateValue::Closure(_) => "Closure".to_owned(),
        TemplateValue::Object(_) => "object".to_owned(),
        TemplateValue::Other(value) => debug_type(value).to_owned(),
    };

    super::report_throttled(InvalidTemplate::new(
        theme_code,
        name,
        &format!(
            "a name of letters, digits, dashes or underscores other than {}, mapped to a class with a public applyFilter() method, is required; [{given}] given",
            super::RESERVED.join(", ")
        ),
    ));

    false
}

/// `app(TemplateRegistry::class)`: the registry the container holds for the current request, the
/// package's own unless another is bound.
pub async fn registry() -> laravel::Result<Arc<dyn TemplateRegistry>> {
    Ok(laravel::once(|| async {
        match laravel::resolve::<dyn TemplateRegistry>().await {
            Ok(bound) => Arc::<dyn TemplateRegistry>::from(bound),
            Err(_) => Arc::new(PackageTemplateRegistry::default()) as Arc<dyn TemplateRegistry>,
        }
    })
    .await)
}

/// `isInstalled($themeCode)`: whether the storefront theme is configured.
pub(super) fn is_installed(theme_code: &str) -> bool {
    config::get("themes.shop")
        .and_then(|themes| themes.get(theme_code))
        .is_some_and(|theme| theme.is_object() || theme.is_array())
}

/// `TemplateRegistry::DEFAULTS`: the package's own templates.
fn defaults() -> Templates {
    [
        ("small", <super::Small as super::Template>::CLASS),
        ("medium", <super::Medium as super::Template>::CLASS),
        ("large", <super::Large as super::Template>::CLASS),
    ]
    .into_iter()
    .map(|(name, class)| (name.to_owned(), class.to_owned()))
    .collect()
}

/// The configured template set at a configuration key, or `None` when it is not an array; entries
/// [`super::configure`] set to a closure or an object carry it.
fn configured_templates(key: &str) -> Option<ConfiguredTemplates> {
    let entries: Vec<(String, Value)> = match config::get(key)? {
        Value::Object(map) => map.iter().map(|(name, value)| (name.clone(), value.clone())).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, value)| (index.to_string(), value.clone()))
            .collect(),
        _ => return None,
    };

    Some(
        entries
            .into_iter()
            .map(|(name, value)| {
                let template = super::configured_template(&format!("{key}.{name}")).unwrap_or(match value {
                    Value::String(class) => TemplateValue::Class(class),
                    other => TemplateValue::Other(other),
                });

                (name, template)
            })
            .collect(),
    )
}

fn class_of(template: &TemplateValue) -> Option<String> {
    match template {
        TemplateValue::Class(class) => Some(class.clone()),
        _ => None,
    }
}

/// PHP's `===` over two configured template sets: the same names in the same order, each with the
/// same class or value, or the very same closure or object.
fn same_templates(left: &ConfiguredTemplates, right: &ConfiguredTemplates) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|((left_name, left), (right_name, right))| {
            left_name == right_name
                && match (left, right) {
                    (TemplateValue::Class(left), TemplateValue::Class(right)) => left == right,
                    (TemplateValue::Other(left), TemplateValue::Other(right)) => left == right,
                    (TemplateValue::Closure(left), TemplateValue::Closure(right)) => Arc::ptr_eq(left, right),
                    (TemplateValue::Object(left), TemplateValue::Object(right)) => Arc::ptr_eq(left, right),
                    _ => false,
                }
        })
}

/// `array_replace($base, $replacements)`: the base entries, each replaced in place by a
/// replacement of the same name, followed by the replacements it lacks.
fn array_replace(mut base: Templates, replacements: Templates) -> Templates {
    for (name, class) in replacements {
        match base.iter_mut().find(|(existing, _)| *existing == name) {
            Some(entry) => entry.1 = class,
            None => base.push((name, class)),
        }
    }

    base
}

/// Whether PHP keeps an array key as a string: a decimal integer without a leading zero or plus
/// sign becomes an integer key.
fn is_string_key(name: &str) -> bool {
    let digits = name.strip_prefix('-').unwrap_or(name);

    let is_integer = !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'))
        && name != "-0"
        && name.parse::<i64>().is_ok();

    !is_integer
}

/// `get_debug_type($value)`.
fn debug_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(number) if number.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "string",
        Value::Array(_) | Value::Object(_) => "array",
    }
}

/// `themeAssetUrl($themeCode, $path)`: the url of an asset in a theme's Vite build, or `None` when
/// the build does not have it.
fn theme_asset_url(theme_code: &str, path: &str) -> Option<String> {
    let vite = config::get(&format!("themes.shop.{theme_code}.vite"))?;

    let text = |key: &str| vite.get(key).and_then(Value::as_str);

    let asset = format!(
        "{}/{}",
        text("package_assets_directory")?.trim_matches('/'),
        path.trim_matches('/')
    );

    crate::support::theme::vite_asset(text("hot_file")?, text("build_directory")?, &asset).ok()
}
