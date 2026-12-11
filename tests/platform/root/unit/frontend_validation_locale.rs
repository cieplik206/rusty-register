//! Port of `tests/Unit/FrontendValidationLocaleTest.php`.
//!
//! The packages' `src/Resources/assets` live under `resources/themes/<panel>/assets` here, so each
//! dataset row reads the vee-validate plugin of that theme. The Rust `regex` crate has no
//! back-references, so `(\w+):\s*\{\s*\.\.\.\1\s*,` captures both names and keeps the entries
//! where they match.

use app::support::core::supported_locales;
use laravel::testing::prelude::*;
use laravel::validation::regex::Regex;

/// The locale codes a plugin registers with `localize()`, read from the `code: { ...code, }`
/// shape every entry in that map uses.
fn registered_validation_locales(relative_path: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_path);

    let source = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));

    let pattern = Regex::new(r"(\w+):\s*\{\s*\.\.\.(\w+)\s*,").expect("the pattern compiles");

    let mut codes: Vec<String> = Vec::new();

    for captures in pattern.captures_iter(&source) {
        if captures[1] == captures[2] && !codes.iter().any(|code| code == &captures[1]) {
            codes.push(captures[1].to_owned());
        }
    }

    codes
}

// ============================================================================
// Client-Side Validation Locales
// ============================================================================

fn registers_every_supported_locale(package: &str, path: &str) {
    let registered = registered_validation_locales(path);

    let missing: Vec<&str> = supported_locales::codes()
        .into_iter()
        .filter(|code| !registered.iter().any(|registered| registered == code))
        .collect();

    assert_eq!(
        missing,
        Vec::<&str>::new(),
        "{package} does not register client-side validation messages for: {}",
        missing.join(", ")
    );
}

#[laravel::test]
async fn should_register_every_supported_locale_in_each_frontend_validation_build__admin_packages_webkul_admin_src_res_ate_js(
    _app: Application,
) {
    registers_every_supported_locale("Admin", "resources/js/admin/plugins/vee-validate.js");
}

#[laravel::test]
async fn should_register_every_supported_locale_in_each_frontend_validation_build__shop_packages_webkul_shop_src_reso_ate_js(
    _app: Application,
) {
    registers_every_supported_locale("Shop", "resources/themes/shop/assets/js/plugins/vee-validate.js");
}

#[laravel::test]
async fn should_register_every_supported_locale_in_each_frontend_validation_build__installer_packages_webkul_installer_src_ate_js(
    _app: Application,
) {
    registers_every_supported_locale(
        "Installer",
        "resources/themes/installer/assets/js/plugins/vee-validate.js",
    );
}

fn registers_no_unsupported_locale(package: &str, path: &str) {
    let supported = supported_locales::codes();

    let unknown: Vec<String> = registered_validation_locales(path)
        .into_iter()
        .filter(|code| !supported.contains(&code.as_str()))
        .collect();

    assert_eq!(
        unknown,
        Vec::<String>::new(),
        "{package} registers client-side validation messages for an unsupported locale: {}",
        unknown.join(", ")
    );
}

#[laravel::test]
async fn should_not_register_a_locale_that_bagisto_does_not_ship__admin_packages_webkul_admin_src_res_ate_js(
    _app: Application,
) {
    registers_no_unsupported_locale("Admin", "resources/js/admin/plugins/vee-validate.js");
}

#[laravel::test]
async fn should_not_register_a_locale_that_bagisto_does_not_ship__shop_packages_webkul_shop_src_reso_ate_js(
    _app: Application,
) {
    registers_no_unsupported_locale("Shop", "resources/themes/shop/assets/js/plugins/vee-validate.js");
}

#[laravel::test]
async fn should_not_register_a_locale_that_bagisto_does_not_ship__installer_packages_webkul_installer_src_ate_js(
    _app: Application,
) {
    registers_no_unsupported_locale(
        "Installer",
        "resources/themes/installer/assets/js/plugins/vee-validate.js",
    );
}
