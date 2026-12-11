//! `app(\Webkul\Product\Helpers\SEO::class)` for the storefront's views.

use minijinja::Error;
use serde_json::json;

use crate::product::helpers::seo::json_encode_hex;
use crate::support::core::{self, config::is_truthy};
use crate::support::routes;

/// Port of `SEO::getCategoryJsonLd`: the store as a schema.org `WebSite`, with its search action
/// while the rich snippets offer the search field.
pub fn seo_category_json_ld() -> Result<String, Error> {
    let core = core::current();

    let mut data = json!({
        "@type": "WebSite",
        "@context": "http://schema.org",
        "url": laravel::config().app.url,
    });

    if is_truthy(&core.config_data("catalog.rich_snippets.categories.show_search_input_field")) {
        let search = routes::url("shop.search.index", vec![])
            .map_err(|error| Error::new(minijinja::ErrorKind::InvalidOperation, error.to_string()))?;

        data["potentialAction"] = json!({
            "@type": "SearchAction",
            "target": format!("{search}?query={{search_term_string}}"),
            "query-input": "required name=search_term_string",
        });
    }

    Ok(json_encode_hex(&data))
}
