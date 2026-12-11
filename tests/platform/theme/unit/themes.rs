//! Port of `Theme/tests/Unit/ThemesTest.php`.
//!
//! `config([...])` sets the key over the dumped Bagisto configuration with `config::set`, and
//! `themes()->getChannelThemes()` is `theme::channel_themes()`.

use app::support::core::config;
use app::support::theme;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

// ============================================================================
// Channel Themes
// ============================================================================

#[laravel::test]
async fn should_build_each_storefront_theme_with_the_views_namespace_and_vite_build_it_registers(_app: Application) {
    let mut namespaced = match config::get("themes.shop.default") {
        Some(Value::Object(default)) => default.clone(),
        _ => serde_json::Map::new(),
    };
    namespaced.extend(
        json!({
            "name": "Namespaced",
            "views_namespace": "namespaced",
            "vite": {
                "hot_file": "shop-namespaced-vite.hot",
                "build_directory": "themes/shop/namespaced/build",
                "package_assets_directory": "src/Resources/assets",
            },
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    );
    config::set("themes.shop.namespaced", Value::Object(namespaced));

    let theme = theme::channel_themes()
        .into_iter()
        .find(|theme| theme.code == "namespaced")
        .expect("the namespaced theme is built");

    assert_eq!(theme.views_namespace.as_deref(), Some("namespaced"));
    assert_eq!(Some(&theme.vite), config::get("themes.shop.namespaced.vite"));
}
