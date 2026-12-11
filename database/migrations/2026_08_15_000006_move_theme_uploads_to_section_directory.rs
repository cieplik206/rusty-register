// Ported from the Bagisto migration 2026_08_15_000006_move_theme_uploads_to_section_directory.php
//
// The migration moves files and rewrites stored paths left by installs older than 2.5. A fresh
// install has nothing to move, so the port runs it as a guard: it refuses to continue when it
// finds legacy paths instead of leaving them unconverted.
use laravel::db::{self, Transaction, col};

pub async fn migrate(_tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let legacy = LEGACY_PATHS.iter().map(|(table, column, prefix)| (table, column, prefix));

    for (table, column, prefix) in legacy {
        let found = db::table(*table)
            .filter(col(*column).contains(*prefix))
            .exists()
            .await?;

        if found {
            return Err(laravel::Error::msg(format!(
                "{table}.{column} holds legacy storage paths ({prefix}...) which this port cannot migrate yet"
            )));
        }
    }

    Ok(())
}

const LEGACY_PATHS: [(&str, &str, &str); 2] = [
    ("theme_section_translations", "options", "storage/theme/"),
    ("theme_section_translations", "options", "storage/section/"),
];
