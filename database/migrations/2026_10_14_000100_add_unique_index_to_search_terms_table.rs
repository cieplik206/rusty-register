// Ported from packages/Webkul/Marketing/src/Providers/../Database/Migrations/2026_10_14_000100_add_unique_index_to_search_terms_table.php
use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("search_terms", |table| {
            table.unique(["term", "channel_id", "locale"]).name("search_terms_term_channel_locale_unique");
        })
        .await?;

    Ok(())
}
