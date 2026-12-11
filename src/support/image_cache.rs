//! Port of the `Webkul\ImageCache` package's request-scoped template state.

/// `TemplateRegistry::PINNED_THEME`: the request attribute naming the theme whose image cache
/// templates a request's images are cut with (set by the theme preview).
pub const PINNED_THEME: &str = crate::image_cache::PINNED_THEME;

/// `request()->attributes->set(TemplateRegistry::PINNED_THEME, $themeCode)`: cut the current
/// request's images (and name them in resized URLs) as the theme `theme_code` does.
pub fn pin_theme(theme_code: &str) {
    crate::image_cache::pin_theme(Some(theme_code));
}
