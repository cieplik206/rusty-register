//! `Shop\SectionTableSeeder`: the storefront's home page sections and their content in every allowed locale.
//!
//! `sample_sections` adds the demo store's category and product carousels for the demo product seeder.
//! The markup below keeps the PHP source's indentation and trailing spaces, because it is stored verbatim.

use laravel::db::{self, col, values};
use serde_json::{Value, json};

use super::{InstallParameters, store_image, sync_sequences};
use crate::models::theme::SectionTranslation;
use crate::theme::SectionTypeEnum;

/// Section id, type, and the translation key of its name.
const SECTIONS: [(i32, &str, &str); 8] = [
    (1, "image_carousel", "image-carousel"),
    (2, "static_content", "offer-information"),
    (5, "static_content", "top-collections"),
    (6, "static_content", "bold-collections"),
    (8, "static_content", "game-container"),
    (10, "static_content", "bold-collections"),
    (12, "services_content", "services-content"),
    (13, "footer_links", "footer-links"),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("theme_sections").delete().await?;
    db::table("theme_section_translations").delete().await?;

    let now = laravel::now();

    let sections: Vec<_> = SECTIONS
        .iter()
        .map(|&(id, kind, name)| {
            values! {
                id: id,
                "type": kind,
                name: trans(&format!("{name}.name"), &params.default_locale),
                sort_order: id,
                status: true,
                channel_id: 1,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("theme_sections").insert(sections).await?;

    for locale in &params.allowed_locales {
        let options = [
            (1, image_carousel(locale).await?),
            (2, offer_information(locale)),
            (5, top_collections(locale).await?),
            (6, bold_collections(locale).await?),
            (8, game_container(locale).await?),
            (10, bold_collections_2(locale).await?),
            (12, services_content(locale)),
            (13, footer_links(locale)),
        ];

        let translations: Vec<_> = options
            .into_iter()
            .map(|(section_id, options)| {
                values! {
                    section_id: section_id,
                    locale: locale,
                    options: options,
                }
            })
            .collect();

        db::table("theme_section_translations").insert(translations).await?;
    }

    sync_sequences(&["theme_sections"]).await
}

async fn image_carousel(locale: &str) -> laravel::Result<Value> {
    const LINKS: [&str; 6] = [
        "#formal-wear-female",
        "#formal-wear-men",
        "#active-wear-female",
        "#smart-home-automation",
        "#mobile-phones-accessories",
        "#laptops-tablets",
    ];

    let title = trans("image-carousel.sliders.title", locale);
    let mut images = Vec::new();

    for (number, link) in (1..).zip(LINKS) {
        let image = store_image(
            "themes/default/sections/1",
            &format!("theme/sliders/{locale}/{number}.webp"),
            Some(&format!("theme/sliders/en/{number}.webp")),
        )
        .await?;

        images.push(json!({ "title": title, "link": link, "image": image }));
    }

    Ok(json!({ "images": images }))
}

fn offer_information(locale: &str) -> Value {
    let title = trans("offer-information.content.title", locale);

    let html = format!(r##"<div class="home-offer"><h1>{title}</h1></div>"##);

    json!({ "html": html, "css": OFFER_INFORMATION_CSS })
}

async fn top_collections(locale: &str) -> laravel::Result<Value> {
    let title = trans("top-collections.content.title", locale);
    let image_1 = embed_image(5, locale, 1).await?;
    let image_2 = embed_image(5, locale, 2).await?;
    let image_3 = embed_image(5, locale, 3).await?;
    let image_4 = embed_image(5, locale, 4).await?;
    let image_5 = embed_image(5, locale, 5).await?;
    let image_6 = embed_image(5, locale, 6).await?;

    let html = format!(
        r##"<div class="top-collection-container">
                                <div class="top-collection-header">
                                    <h2>{title}</h2>
                                </div>

                                <div class="top-collection-grid container">
                                    <div class="top-collection-card">
                                        <a href="#electronics" aria-label="{title}">
                                            <img src="" data-src="{image_1}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>

                                    <div class="top-collection-card">
                                        <a href="#mens" aria-label="{title}">
                                            <img src="" data-src="{image_2}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>

                                    <div class="top-collection-card">
                                        <a href="#womens" aria-label="{title}">
                                            <img src="" data-src="{image_3}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>

                                    <div class="top-collection-card">
                                        <a href="#formal-wear-men" aria-label="{title}">
                                            <img src="" data-src="{image_4}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>

                                    <div class="top-collection-card">
                                        <a href="#formal-wear-female" aria-label="{title}">
                                            <img src="" data-src="{image_5}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>

                                    <div class="top-collection-card">
                                        <a href="#wellness" aria-label="{title}">
                                            <img src="" data-src="{image_6}" class="lazy" width="396" height="396" alt="{title}">
                                        </a>
                                    </div>
                                </div>
                            </div>"##
    );

    Ok(json!({ "html": html, "css": TOP_COLLECTIONS_CSS }))
}

async fn bold_collections(locale: &str) -> laravel::Result<Value> {
    let image_7 = embed_image(6, locale, 7).await?;
    let title = trans("bold-collections.content.title", locale);
    let description = trans("bold-collections.content.description", locale);
    let btn_title = trans("bold-collections.content.btn-title", locale);

    let html = format!(
        r##"<div class="section-gap bold-collections container">
                                <div class="inline-col-wrapper">
                                    <div class="inline-col-image-wrapper">
                                        <img src="" data-src="{image_7}" class="lazy" width="632" height="510" alt="{title}">
                                    </div>

                                    <div class="inline-col-content-wrapper">
                                        <h2 class="inline-col-title"> {title} </h2> 
                                        
                                        <p class="inline-col-description">{description}</p>
                                        
                                        <a href="#wellness">
                                            <button class="primary-button max-md:rounded-lg max-md:px-4 max-md:py-2.5 max-md:text-sm">{btn_title}</button>
                                        </a>
                                    </div>
                                </div>
                            </div>"##
    );

    Ok(json!({ "html": html, "css": BOLD_COLLECTIONS_CSS }))
}

async fn game_container(locale: &str) -> laravel::Result<Value> {
    let title = trans("game-container.content.title", locale);
    let image_8 = embed_image(8, locale, 8).await?;
    let sub_title_1 = trans("game-container.content.sub-title-1", locale);
    let image_9 = embed_image(8, locale, 9).await?;
    let sub_title_2 = trans("game-container.content.sub-title-2", locale);

    let html = format!(
        r##"<div class="section-game">
                                <div class="section-title">
                                    <h2>{title}</h2> 
                                </div>

                                <div class="section-gap container">
                                    <div class="collection-card-wrapper">
                                        <div class="single-collection-card">
                                            <a href="#active-wear">
                                                <img src="" data-src="{image_8}" class="lazy" width="615" height="600" alt="{title}">
                                                
                                                <h3 class="overlay-text">{sub_title_1}</h3> 
                                            </a>
                                        </div>

                                        <div class="single-collection-card">
                                            <a href="#active-wear-female">
                                                <img src="" data-src="{image_9}" class="lazy" width="615" height="600" alt="{title}">
                                                
                                                <h3 class="overlay-text"> {sub_title_2} </h3> 
                                            </a>
                                        </div>
                                    </div>
                                </div>
                            </div>"##
    );

    Ok(json!({ "html": html, "css": GAME_CONTAINER_CSS }))
}

async fn bold_collections_2(locale: &str) -> laravel::Result<Value> {
    let image_10 = embed_image(10, locale, 10).await?;
    let title = trans("bold-collections-2.content.title", locale);
    let description = trans("bold-collections-2.content.description", locale);
    let btn_title = trans("bold-collections-2.content.btn-title", locale);

    let html = format!(
        r##"<div class="section-gap bold-collections container">
                                <div class="inline-col-wrapper direction-rtl">
                                    <div class="inline-col-image-wrapper">
                                        <img src="" data-src="{image_10}" class="lazy" width="632" height="510" alt="{title}">
                                    </div>

                                    <div class="inline-col-content-wrapper direction-ltr">
                                        <h2 class="inline-col-title">{title}</h2> 
                                        
                                        <p class="inline-col-description">{description}</p>
                                        
                                        <a href="#electronics">
                                            <button class="primary-button max-md:rounded-lg max-md:px-4 max-md:py-2.5 max-md:text-sm">{btn_title}</button>
                                        </a>
                                    </div>
                                </div>
                            </div>"##
    );

    Ok(json!({ "html": html, "css": BOLD_COLLECTIONS_2_CSS }))
}

fn services_content(locale: &str) -> Value {
    const SERVICES: [(&str, &str); 4] = [
        ("free-shipping", "icon-truck"),
        ("product-replace", "icon-product"),
        ("emi-available", "icon-dollar-sign"),
        ("time-support", "icon-support"),
    ];

    let services: Vec<_> = SERVICES
        .iter()
        .map(|&(service, icon)| {
            json!({
                "title": trans(&format!("services-content.title.{service}"), locale),
                "description": trans(&format!("services-content.description.{service}-info"), locale),
                "service_icon": icon,
            })
        })
        .collect();

    json!({ "services": services })
}

fn footer_links(locale: &str) -> Value {
    const COLUMN_1: [(&str, &str); 6] = [
        ("page/about-us", "about-us"),
        ("contact-us", "contact-us"),
        ("page/customer-service", "customer-service"),
        ("page/whats-new", "whats-new"),
        ("page/terms-of-use", "terms-of-use"),
        ("page/terms-conditions", "terms-conditions"),
    ];

    const COLUMN_2: [(&str, &str); 5] = [
        ("page/privacy-policy", "privacy-policy"),
        ("page/payment-policy", "payment-policy"),
        ("page/shipping-policy", "shipping-policy"),
        ("page/refund-policy", "refund-policy"),
        ("page/return-policy", "return-policy"),
    ];

    let links = |column: &[(&str, &str)]| -> Vec<Value> {
        column
            .iter()
            .map(|&(url, title)| {
                json!({
                    "url": url,
                    "title": trans(&format!("footer-links.options.{title}"), locale),
                })
            })
            .collect()
    };

    json!({ "column_1": links(&COLUMN_1), "column_2": links(&COLUMN_2) })
}

/// Store a section's static image and return the media reference its markup embeds
/// (`bagisto_theme_storage()->mediaReference()`), or an empty string when there's no image.
async fn embed_image(section: i32, locale: &str, number: i32) -> laravel::Result<String> {
    let path = store_image(
        &format!("themes/default/sections/{section}"),
        &format!("theme/static/{locale}/{number}.webp"),
        Some(&format!("theme/static/en/{number}.webp")),
    )
    .await?;

    Ok(path.map(|path| format!("__media__/{path}")).unwrap_or_default())
}

/// `sampleSections($parameters)`: the demo store's category carousel and product carousels, then
/// the image and collection links pointed at the sample categories.
pub async fn sample_sections(params: &InstallParameters) -> laravel::Result<()> {
    let now = laravel::now();

    let sections: Vec<_> = SAMPLE_SECTIONS
        .iter()
        .map(|&(id, kind, name, _)| {
            values! {
                id: id,
                "type": kind.value(),
                name: trans(&format!("{name}.name"), &params.default_locale),
                sort_order: id,
                status: true,
                channel_id: 1,
                created_at: &now,
                updated_at: &now,
            }
        })
        .collect();

    db::table("theme_sections").insert(sections).await?;

    for locale in &params.allowed_locales {
        let translations: Vec<_> = SAMPLE_SECTIONS
            .iter()
            .map(|&(id, _, name, filters)| {
                let options = match filters {
                    SampleFilters::Categories => json!({
                        "filters": { "parent_id": 1, "sort": "asc", "limit": 12 },
                    }),
                    SampleFilters::Products { category_id, sort } => json!({
                        "title": trans(&format!("{name}.options.title"), locale),
                        "filters": { "category_id": category_id, "sort": sort, "limit": 12 },
                    }),
                };

                values! {
                    section_id: id,
                    locale: locale,
                    options: options,
                }
            })
            .collect();

        db::table("theme_section_translations").insert(translations).await?;
    }

    update_links_for_sample_products().await?;

    sync_sequences(&["theme_sections"]).await
}

/// What a sample carousel lists: the root's child categories, or a category's products.
#[derive(Clone, Copy)]
enum SampleFilters {
    Categories,
    Products { category_id: i32, sort: &'static str },
}

/// Section id, type, the translation key of its name and title, and what it lists.
const SAMPLE_SECTIONS: [(i32, SectionTypeEnum, &str, SampleFilters); 5] = [
    (
        3,
        SectionTypeEnum::CategoryCarousel,
        "categories-collections",
        SampleFilters::Categories,
    ),
    (
        4,
        SectionTypeEnum::ProductCarousel,
        "mens-collection",
        SampleFilters::Products {
            category_id: 2,
            sort: "created_at-desc",
        },
    ),
    (
        7,
        SectionTypeEnum::ProductCarousel,
        "womens-collection",
        SampleFilters::Products {
            category_id: 4,
            sort: "created_at-desc",
        },
    ),
    (
        9,
        SectionTypeEnum::ProductCarousel,
        "kids-collection",
        SampleFilters::Products {
            category_id: 3,
            sort: "price-desc",
        },
    ),
    (
        11,
        SectionTypeEnum::ProductCarousel,
        "book-tickets",
        SampleFilters::Products {
            category_id: 26,
            sort: "name-asc",
        },
    ),
];

/// `updateLinksForSampleProducts()`: the image carousel and collection links seeded as `#slug`
/// placeholders now point at the sample categories.
async fn update_links_for_sample_products() -> laravel::Result<()> {
    const CATEGORY_SLUGS: [&str; 11] = [
        "formal-wear-female",
        "formal-wear-men",
        "active-wear-female",
        "smart-home-automation",
        "mobile-phones-accessories",
        "laptops-tablets",
        "electronics",
        "mens",
        "womens",
        "wellness",
        "active-wear",
    ];

    let translations = SectionTranslation::query()
        .filter(col("section_id").is_in([1, 5, 6, 8, 10]))
        .get()
        .await?;

    for translation in translations {
        let mut options = translation.options.as_ref().map(Value::to_string).unwrap_or_default();

        for slug in CATEGORY_SLUGS {
            options = options.replace(&format!("#{slug}"), slug);
        }

        let options: Option<Value> = serde_json::from_str(&options).ok();

        db::table("theme_section_translations")
            .filter(col("id").eq(translation.id))
            .update(values! { options: options })
            .await?;
    }

    Ok(())
}

fn trans(key: &str, locale: &str) -> String {
    super::trans(&format!("shop.theme-customizations.{key}"), locale)
}

const OFFER_INFORMATION_CSS: &str = r##".home-offer h1 {display: block;font-weight: 500;text-align: center;font-size: 22px;font-family: DM Serif Display;background-color: #E8EDFE;padding-top: 20px;padding-bottom: 20px;}@media (max-width:768px){.home-offer h1 {font-size:18px;padding-top: 10px;padding-bottom: 10px;}@media (max-width:525px) {.home-offer h1 {font-size:14px;padding-top: 6px;padding-bottom: 6px;}}"##;

const TOP_COLLECTIONS_CSS: &str = r##".top-collection-container {overflow: hidden;}.top-collection-header {padding-left: 15px;padding-right: 15px;text-align: center;font-size: 70px;line-height: 90px;color: #060C3B;margin-top: 80px;}.top-collection-header h2 {max-width: 595px;margin-left: auto;margin-right: auto;font-family: DM Serif Display;}.top-collection-grid {display: flex;flex-wrap: wrap;gap: 32px;justify-content: center;margin-top: 60px;width: 100%;margin-right: auto;margin-left: auto;padding-right: 90px;padding-left: 90px;}.top-collection-card {position: relative;background: #f9fafb;overflow:hidden;border-radius:20px;}.top-collection-card img {border-radius: 16px;max-width: 100%;text-indent:-9999px;transition: transform 300ms ease;transform: scale(1);}.top-collection-card:hover img {transform: scale(1.05);transition: all 300ms ease;}.top-collection-card h3 {color: #060C3B;font-size: 30px;font-family: DM Serif Display;transform: translateX(-50%);width: max-content;left: 50%;bottom: 30px;position: absolute;margin: 0;font-weight: inherit;}@media not all and (min-width: 525px) {.top-collection-header {margin-top: 28px;font-size: 20px;line-height: 1.5;}.top-collection-grid {gap: 10px}}@media not all and (min-width: 768px) {.top-collection-header {margin-top: 30px;font-size: 28px;line-height: 3;}.top-collection-header h2 {line-height:2; margin-bottom:20px;} .top-collection-grid {gap: 14px}} @media not all and (min-width: 1024px) {.top-collection-grid {padding-left: 30px;padding-right: 30px;}}@media (max-width: 768px) {.top-collection-grid { row-gap:15px; column-gap:0px;justify-content: space-between;margin-top: 0px;} .top-collection-card{width:48%} .top-collection-card img {width:100%;} .top-collection-card h3 {font-size:24px; bottom: 16px;}}@media (max-width:520px) { .top-collection-grid{padding-left: 15px;padding-right: 15px;} .top-collection-card h3 {font-size:18px; bottom: 10px;}}"##;

const BOLD_COLLECTIONS_CSS: &str = r##".section-gap{margin-top:80px}.direction-ltr{direction:ltr}.direction-rtl{direction:rtl}.inline-col-wrapper{display:grid;grid-template-columns:auto 1fr;grid-gap:60px;align-items:center}.inline-col-wrapper .inline-col-image-wrapper{overflow:hidden}.inline-col-wrapper .inline-col-image-wrapper img{max-width:100%;height:auto;border-radius:16px;text-indent:-9999px}.inline-col-wrapper .inline-col-content-wrapper{display:flex;flex-wrap:wrap;gap:20px;max-width:464px}.inline-col-wrapper .inline-col-content-wrapper .inline-col-title{max-width:442px;font-size:60px;font-weight:400;color:#060c3b;line-height:70px;font-family:DM Serif Display;margin:0}.inline-col-wrapper .inline-col-content-wrapper .inline-col-description{margin:0;font-size:18px;color:#6e6e6e;font-family:Poppins}@media (max-width:991px){.inline-col-wrapper{grid-template-columns:1fr;grid-gap:16px}.inline-col-wrapper .inline-col-content-wrapper{gap:10px}} @media (max-width:768px){.inline-col-wrapper .inline-col-image-wrapper img {width:100%;} .inline-col-wrapper .inline-col-content-wrapper .inline-col-title{font-size:28px !important;line-height:normal !important}} @media (max-width:525px){.inline-col-wrapper .inline-col-content-wrapper .inline-col-title{font-size:20px !important;} .inline-col-description{font-size:16px} .inline-col-wrapper{grid-gap:10px}}"##;

const GAME_CONTAINER_CSS: &str = r##".section-game {overflow: hidden;}.section-title,.section-title h2{font-weight:400;font-family:DM Serif Display}.section-title{margin-top:80px;padding-left:15px;padding-right:15px;text-align:center;line-height:90px}.section-title h2{font-size:70px;color:#060c3b;max-width:595px;margin:auto}.collection-card-wrapper{display:flex;flex-wrap:wrap;justify-content:center;gap:30px}.collection-card-wrapper .single-collection-card{position:relative}.collection-card-wrapper .single-collection-card img{border-radius:16px;background-color:#f5f5f5;max-width:100%;height:auto;text-indent:-9999px}.collection-card-wrapper .single-collection-card .overlay-text{font-size:50px;font-weight:400;max-width:234px;font-style:italic;color:#060c3b;font-family:DM Serif Display;position:absolute;bottom:30px;left:30px;margin:0}@media (max-width:1024px){.section-title{padding:0 30px}}@media (max-width:991px){.collection-card-wrapper{flex-wrap:wrap}}@media (max-width:768px) {.collection-card-wrapper .single-collection-card .overlay-text{font-size:32px; bottom:20px}.section-title{margin-top:32px}.section-title h2{font-size:28px;line-height:normal}} @media (max-width:525px){.collection-card-wrapper .single-collection-card .overlay-text{font-size:18px; bottom:10px} .section-title{margin-top:28px}.section-title h2{font-size:20px;} .collection-card-wrapper{gap:10px; 15px; row-gap:15px; column-gap:0px;justify-content: space-between;margin-top: 15px;} .collection-card-wrapper .single-collection-card {width:48%;}}"##;

const BOLD_COLLECTIONS_2_CSS: &str = r##".section-gap{margin-top:80px}.direction-ltr{direction:ltr}.direction-rtl{direction:rtl}.inline-col-wrapper{display:grid;grid-template-columns:auto 1fr;grid-gap:60px;align-items:center}.inline-col-wrapper .inline-col-image-wrapper{overflow:hidden}.inline-col-wrapper .inline-col-image-wrapper img{max-width:100%;height:auto;border-radius:16px;text-indent:-9999px}.inline-col-wrapper .inline-col-content-wrapper{display:flex;flex-wrap:wrap;gap:20px;max-width:464px}.inline-col-wrapper .inline-col-content-wrapper .inline-col-title{max-width:442px;font-size:60px;font-weight:400;color:#060c3b;line-height:70px;font-family:DM Serif Display;margin:0}.inline-col-wrapper .inline-col-content-wrapper .inline-col-description{margin:0;font-size:18px;color:#6e6e6e;font-family:Poppins}@media (max-width:991px){.inline-col-wrapper{grid-template-columns:1fr;grid-gap:16px}.inline-col-wrapper .inline-col-content-wrapper{gap:10px}}@media (max-width:768px) {.inline-col-wrapper .inline-col-image-wrapper img {max-width:100%;}.inline-col-wrapper .inline-col-content-wrapper{max-width:100%;justify-content:center; text-align:center} .section-gap{padding:0 30px; gap:20px;margin-top:24px} .bold-collections{margin-top:32px;}} @media (max-width:525px){.inline-col-wrapper .inline-col-content-wrapper{gap:10px} .inline-col-wrapper .inline-col-content-wrapper .inline-col-title{font-size:20px;line-height:normal} .section-gap{padding:0 15px; gap:15px;margin-top:10px} .bold-collections{margin-top:28px;}  .inline-col-description{font-size:16px !important} .inline-col-wrapper{grid-gap:15px}"##;
