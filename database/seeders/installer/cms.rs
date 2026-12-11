//! `CMS\CMSPagesTableSeeder`: the static pages, their content in every allowed locale, and their channel.

use laravel::db::{self, values};

use super::{InstallParameters, sync_sequences, trans};

/// Page id, URL key (also its translation key), meta title, and meta keywords.
const PAGES: [(i32, &str, &str, &str); 10] = [
    (1, "about-us", "about us", "aboutus"),
    (2, "return-policy", "return policy", "return, policy"),
    (3, "refund-policy", "Refund policy", "refund, policy"),
    (4, "terms-conditions", "Terms & Conditions", "term, conditions"),
    (5, "terms-of-use", "Terms of use", "term, use"),
    (6, "customer-service", "Customer Service", "customer, service"),
    (7, "whats-new", "What's New", "new"),
    (8, "payment-policy", "Payment Policy", "payment, policy"),
    (9, "shipping-policy", "Shipping Policy", "shipping, policy"),
    (10, "privacy-policy", "Privacy Policy", "privacy, policy"),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("cms_pages").delete().await?;
    db::table("cms_page_translations").delete().await?;

    let now = laravel::now();

    let pages: Vec<_> = PAGES
        .iter()
        .map(|&(id, ..)| values! { id: id, created_at: &now, updated_at: &now })
        .collect();

    db::table("cms_pages").insert(pages).await?;

    for locale in &params.allowed_locales {
        let translations: Vec<_> = PAGES
            .iter()
            .map(|&(id, url_key, meta_title, meta_keywords)| {
                let content = trans(&format!("cms.pages.{url_key}.content"), locale);

                values! {
                    locale: locale,
                    cms_page_id: id,
                    url_key: url_key,
                    html_content: format!(r#"<div class="static-container"><div class="mb-5">{content}</div></div>"#),
                    page_title: trans(&format!("cms.pages.{url_key}.title"), locale),
                    meta_title: meta_title,
                    meta_description: "",
                    meta_keywords: meta_keywords,
                }
            })
            .collect();

        db::table("cms_page_translations").insert(translations).await?;
    }

    let channels: Vec<_> = PAGES
        .iter()
        .map(|&(id, ..)| values! { cms_page_id: id, channel_id: 1 })
        .collect();

    db::table("cms_page_channels").insert(channels).await?;

    sync_sequences(&["cms_pages"]).await
}
