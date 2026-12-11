//! Port of `packages/Webkul/Marketing/src/Repositories/SearchTermRepository.php` and
//! `packages/Webkul/Marketing/src/Jobs/UpdateCreateSearchTerm.php`.

use laravel::db::{self, col, values};
use laravel::queue::{Queueable, job};

/// One storefront search, as `SearchTermRepository::recordSearch` receives it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Search {
    pub term: String,
    pub results: u32,
    pub channel_id: u32,
    pub locale: String,
}

/// Port of `Webkul\Marketing\Repositories\SearchTermRepository::recordSearch`: counts the search
/// against the term's row for its channel and locale, creating the row in the same statement
/// when there is none, and stores what the search found.
pub async fn record_search(search: Search) -> laravel::Result<()> {
    // Eloquent's upsert stamps both timestamps on insert and `updated_at` on update.
    let now = laravel::now();

    db::table("search_terms")
        .upsert(
            values! {
                term: search.term,
                channel_id: search.channel_id,
                locale: search.locale,
                results: search.results,
                uses: 1,
                created_at: now.clone(),
                updated_at: now,
            },
            ["term", "channel_id", "locale"],
            values! {
                uses: col("search_terms.uses") + 1,
                results: db::excluded("results"),
                updated_at: db::excluded("updated_at"),
            },
        )
        .await?;

    Ok(())
}

/// Port of `Webkul\Marketing\Jobs\UpdateCreateSearchTerm`: records a storefront search.
#[derive(Queueable)]
pub struct UpdateCreateSearchTerm {
    pub search: Search,
}

#[job]
impl UpdateCreateSearchTerm {
    async fn handle(self) -> laravel::Result<()> {
        record_search(self.search).await
    }
}
