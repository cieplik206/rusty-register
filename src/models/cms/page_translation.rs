//! Port of `packages/Webkul/CMS/src/Models/PageTranslation.php`.

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use super::Page;
use crate::models::fake::{current_locale_code, person_title, short_paragraph};

#[model(table = "cms_page_translations")]
pub struct PageTranslation {
    pub id: u32,
    pub page_title: String,
    pub url_key: String,
    pub html_content: Option<String>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub meta_keywords: Option<String>,
    pub locale: String,
    pub cms_page_id: u32,

    #[belongs_to(foreign_key = "cms_page_id")]
    pub page: BelongsTo<Page>,
}

/// Port of `CMS/src/Database/Factories/PageTranslationFactory.php`. Like the PHP factory, it gives
/// no page: create it through `Page::translations` or pass `cms_page_id`.
#[factory(PageTranslation)]
pub struct PageTranslationFactory;

impl PageTranslationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PageTranslation> {
        create!(PageTranslation {
            html_content: short_paragraph(fake),
            locale: current_locale_code(),
            meta_description: person_title(fake),
            meta_title: person_title(fake),
            page_title: person_title(fake),
            url_key: fake.slug(),
            ..
        })
    }
}
