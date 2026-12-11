//! `AttributeOptionTableSeeder`: the color and size options and their labels in every allowed locale.

use laravel::db::{self, values};

use crate::seeders::installer::{InstallParameters, sync_sequences, trans};

/// Option id, translation key, sort order, and attribute id.
const OPTIONS: [(i32, &str, i32, i32); 9] = [
    (1, "red", 1, 23),
    (2, "green", 2, 23),
    (3, "yellow", 3, 23),
    (4, "black", 4, 23),
    (5, "white", 5, 23),
    (6, "s", 1, 24),
    (7, "m", 2, 24),
    (8, "l", 3, 24),
    (9, "xl", 4, 24),
];

pub async fn seed(params: &InstallParameters) -> laravel::Result<()> {
    db::table("attribute_options").delete().await?;
    db::table("attribute_option_translations").delete().await?;

    let options: Vec<_> = OPTIONS
        .iter()
        .map(|&(id, label, sort_order, attribute_id)| {
            values! {
                id: id,
                admin_name: trans(&format!("attribute.attribute-options.{label}"), &params.default_locale),
                sort_order: sort_order,
                attribute_id: attribute_id,
            }
        })
        .collect();

    db::table("attribute_options").insert(options).await?;

    for locale in &params.allowed_locales {
        let translations: Vec<_> = OPTIONS
            .iter()
            .map(|&(id, label, ..)| {
                values! {
                    locale: locale,
                    label: trans(&format!("attribute.attribute-options.{label}"), locale),
                    attribute_option_id: id,
                }
            })
            .collect();

        db::table("attribute_option_translations").insert(translations).await?;
    }

    sync_sequences(&["attribute_options"]).await
}
