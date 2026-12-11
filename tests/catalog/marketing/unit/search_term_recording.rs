//! Port of `packages/Webkul/Marketing/tests/Unit/SearchTermRecordingTest.php`.

use std::sync::{Arc, Mutex};

use app::marketing::search_terms::{self, Search};
use app::models::marketing::SearchTerm;
use app::support::core;
use laravel::db::{self, QueryInfo, values};
use laravel::testing::prelude::*;

/// `core()->getCurrentChannel()->id`.
async fn current_channel_id() -> laravel::Result<u32> {
    core::load()
        .await?
        .current_channel()
        .map(|channel| channel.id)
        .ok_or_else(|| laravel::Error::msg("There is no current channel."))
}

/// `recordSearchOf($term, $results, $channelId, $locale)`: one search of the term, in the current
/// channel when `None`.
async fn record_search_of(term: &str, results: u32, channel_id: Option<u32>, locale: &str) -> laravel::Result<()> {
    let channel_id = match channel_id {
        Some(channel_id) => channel_id,
        None => current_channel_id().await?,
    };

    search_terms::record_search(Search {
        term: term.into(),
        results,
        channel_id,
        locale: locale.into(),
    })
    .await
}

/// `storedTerms($term)`: the rows stored for the term, whatever their channel or locale.
async fn stored_terms(term: &str) -> laravel::Result<Vec<SearchTerm>> {
    SearchTerm::query().filter(SearchTerm::term.eq(term)).get().await
}

// Recording A Search

#[laravel::test]
async fn should_store_a_term_the_first_time_it_is_searched_for(_app: Application) -> laravel::Result<()> {
    record_search_of("alpaca jumper", 4, None, "en").await?;

    let rows = stored_terms("alpaca jumper").await?;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].uses, 1);
    assert_eq!(rows[0].results, 4);

    Ok(())
}

#[laravel::test]
async fn should_count_a_repeated_search_against_the_one_row_rather_than_storing_it_again(
    _app: Application,
) -> laravel::Result<()> {
    record_search_of("alpaca jumper", 4, None, "en").await?;
    record_search_of("alpaca jumper", 4, None, "en").await?;
    record_search_of("alpaca jumper", 4, None, "en").await?;

    let rows = stored_terms("alpaca jumper").await?;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].uses, 3);

    Ok(())
}

#[laravel::test]
async fn should_refresh_the_result_count_to_what_the_latest_search_found(_app: Application) -> laravel::Result<()> {
    record_search_of("alpaca jumper", 4, None, "en").await?;
    record_search_of("alpaca jumper", 9, None, "en").await?;

    assert_eq!(stored_terms("alpaca jumper").await?[0].results, 9);

    Ok(())
}

#[laravel::test]
async fn should_keep_the_same_term_in_another_locale_as_its_own_row(_app: Application) -> laravel::Result<()> {
    record_search_of("alpaca jumper", 1, None, "en").await?;
    record_search_of("alpaca jumper", 1, None, "de").await?;

    assert_eq!(stored_terms("alpaca jumper").await?.len(), 2);

    let mut locales: Vec<String> = stored_terms("alpaca jumper")
        .await?
        .into_iter()
        .map(|row| row.locale)
        .collect();
    locales.sort();
    assert_eq!(locales, vec!["de", "en"]);

    Ok(())
}

// Concurrency

#[laravel::test]
async fn should_let_the_database_refuse_a_second_row_for_the_same_term_channel_and_locale(
    _app: Application,
) -> laravel::Result<()> {
    record_search_of("alpaca jumper", 1, None, "en").await?;

    let duplicate = db::table("search_terms")
        .insert(values! {
            term: "alpaca jumper",
            channel_id: current_channel_id().await?,
            locale: "en",
            uses: 1,
            results: 1,
            display_in_suggested_terms: false,
        })
        .await;

    let error = duplicate.expect_err("the database accepted a second row for the same term");
    assert!(db::is_unique_violation(&error), "{error:#}");

    Ok(())
}

#[laravel::test]
async fn should_count_the_search_against_a_row_this_request_never_created(_app: Application) -> laravel::Result<()> {
    db::table("search_terms")
        .insert(values! {
            term: "alpaca jumper",
            channel_id: current_channel_id().await?,
            locale: "en",
            uses: 1,
            results: 2,
            display_in_suggested_terms: false,
        })
        .await?;

    record_search_of("alpaca jumper", 5, None, "en").await?;

    let rows = stored_terms("alpaca jumper").await?;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].uses, 2);
    assert_eq!(rows[0].results, 5);

    Ok(())
}

#[laravel::test]
async fn should_record_a_term_the_database_has_never_seen_in_one_statement(_app: Application) -> laravel::Result<()> {
    let channel_id = current_channel_id().await?;

    let statements = Arc::new(Mutex::new(Vec::new()));
    let recording = Arc::new(Mutex::new(true));
    {
        let statements = Arc::clone(&statements);
        let recording = Arc::clone(&recording);
        db::listen(move |query: &QueryInfo| {
            if *recording.lock().unwrap_or_else(|error| error.into_inner()) {
                statements
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .push(query.sql.clone());
            }
        });
    }

    record_search_of("alpaca jumper", 4, Some(channel_id), "en").await?;

    *recording.lock().unwrap_or_else(|error| error.into_inner()) = false;
    let statements = statements.lock().unwrap_or_else(|error| error.into_inner()).clone();

    assert_eq!(statements.len(), 1, "{statements:?}");
    assert_eq!(stored_terms("alpaca jumper").await?[0].uses, 1);

    Ok(())
}
