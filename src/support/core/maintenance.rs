//! Port of Bagisto's `PreventRequestsDuringMaintenance` override: the admin panel stays reachable
//! while the storefront is down.

/// `getExcludedPaths()`: the paths maintenance mode lets through, the admin URL and every path
/// under it included, as `down` writes them into the down file.
pub fn excluded_paths() -> Vec<String> {
    let admin_url = super::config::admin_url();
    let admin_url = admin_url.trim_matches('/');

    if admin_url.is_empty() {
        return Vec::new();
    }

    vec![admin_url.to_owned(), format!("{admin_url}/*")]
}
