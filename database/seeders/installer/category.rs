//! `Category\CategoryTableSeeder`: the root category and its name in every allowed locale, and the
//! sample categories the demo product seeder adds.

use laravel::db::{self, values};

use super::{InstallParameters, store_image, sync_sequences, trans};

/// The sample categories as `(id, position, _lft, _rgt, parent_id, has_logo)`, in the PHP order.
const SAMPLE_CATEGORIES: [(i32, i32, i32, i32, i32, bool); 40] = [
    (2, 1, 2, 11, 1, true),
    (3, 3, 22, 31, 1, true),
    (4, 2, 12, 21, 1, true),
    (5, 1, 3, 4, 2, false),
    (6, 2, 5, 6, 2, false),
    (7, 3, 7, 8, 2, false),
    (8, 4, 9, 10, 2, false),
    (9, 1, 13, 14, 4, false),
    (10, 2, 15, 16, 4, false),
    (11, 3, 17, 18, 4, false),
    (12, 4, 19, 20, 4, false),
    (13, 1, 23, 24, 3, false),
    (14, 2, 25, 26, 3, false),
    (15, 3, 27, 28, 3, false),
    (16, 4, 29, 30, 3, false),
    (17, 4, 32, 39, 1, true),
    (18, 1, 33, 34, 17, false),
    (19, 2, 35, 36, 17, false),
    (20, 3, 37, 38, 17, false),
    (21, 5, 40, 51, 1, true),
    (22, 1, 41, 42, 21, false),
    (23, 2, 43, 46, 21, false),
    (24, 1, 44, 45, 23, false),
    (25, 3, 47, 48, 21, false),
    (26, 4, 49, 50, 21, false),
    (27, 6, 52, 61, 1, true),
    (28, 1, 53, 54, 27, false),
    (29, 2, 55, 56, 27, false),
    (30, 3, 57, 58, 27, false),
    (31, 4, 59, 60, 27, false),
    (32, 7, 62, 71, 1, true),
    (33, 1, 63, 64, 32, false),
    (34, 2, 65, 66, 32, false),
    (35, 3, 67, 68, 32, false),
    (36, 4, 69, 70, 32, false),
    (37, 8, 72, 81, 1, true),
    (38, 1, 73, 74, 37, false),
    (39, 2, 75, 76, 37, false),
    (40, 3, 77, 78, 37, false),
    (41, 4, 79, 80, 37, false),
];

/// The `category-translation.{id}.*` keys and the column each one fills.
const TRANSLATED_COLUMNS: [(&str, &str); 7] = [
    ("name", "name"),
    ("slug", "slug"),
    ("url_path", "url-path"),
    ("description", "description"),
    ("meta_title", "meta-title"),
    ("meta_description", "meta-description"),
    ("meta_keywords", "meta-keywords"),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("categories").delete().await?;
    db::table("category_translations").delete().await?;

    let now = laravel::now();

    db::table("categories")
        .insert(values! {
            id: 1,
            position: 1,
            logo_path: None::<&str>,
            status: true,
            _lft: 1,
            _rgt: 82,
            parent_id: None::<i32>,
            banner_path: None::<&str>,
            created_at: &now,
            updated_at: &now,
        })
        .await?;

    for locale in &params.allowed_locales {
        db::table("category_translations")
            .insert(values! {
                name: trans("category.categories.name", locale),
                slug: "root",
                url_path: "",
                description: trans("category.categories.description", locale),
                meta_title: "",
                meta_description: "",
                meta_keywords: "",
                category_id: 1,
                locale: locale,
            })
            .await?;
    }

    sync_sequences(&["categories"]).await
}

/// `sampleCategories($parameters)`: the demo store's category tree, its texts in every allowed
/// locale, and the attributes each category filters its products by.
pub async fn sample_categories(params: &InstallParameters) -> laravel::Result<()> {
    let now = laravel::now();

    let mut categories = Vec::new();

    for (id, position, lft, rgt, parent_id, has_logo) in SAMPLE_CATEGORIES {
        let logo_path = if has_logo {
            store_image(&format!("categories/{id}"), &format!("category/{id}/1.webp"), None).await?
        } else {
            None
        };

        categories.push(values! {
            id: id,
            position: position,
            logo_path: logo_path,
            status: true,
            display_mode: "products_and_description",
            _lft: lft,
            _rgt: rgt,
            parent_id: parent_id,
            additional: None::<&str>,
            banner_path: None::<&str>,
            created_at: &now,
            updated_at: &now,
        });
    }

    db::table("categories").insert(categories).await?;

    for locale in &params.allowed_locales {
        let translations: Vec<_> = SAMPLE_CATEGORIES
            .iter()
            .map(|&(id, ..)| {
                TRANSLATED_COLUMNS
                    .iter()
                    .fold(values! { category_id: id }, |row, (column, key)| {
                        row.set(
                            column,
                            trans(&format!("sample-categories.category-translation.{id}.{key}"), locale),
                        )
                    })
                    .set("locale_id", None::<i32>)
                    .set("locale", locale.as_str())
            })
            .collect();

        db::table("category_translations").insert(translations).await?;
    }

    let filterable_attributes: Vec<_> = SAMPLE_CATEGORIES
        .iter()
        .flat_map(|&(id, ..)| {
            filterable_attributes(id)
                .iter()
                .map(move |&attribute_id| values! { category_id: id, attribute_id: attribute_id })
        })
        .collect();

    db::table("category_filterable_attributes")
        .insert(filterable_attributes)
        .await?;

    sync_sequences(&["categories"]).await
}

/// The attributes a sample category filters its products by: all four for clothing, only price
/// for e-books, movie passes and bookings, and no brand for audio devices.
fn filterable_attributes(category_id: i32) -> &'static [i32] {
    match category_id {
        19..=26 => &[11],
        30 => &[11, 23, 24],
        _ => &[11, 23, 24, 25],
    }
}
