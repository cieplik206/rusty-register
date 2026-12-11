//! Port of `packages/Webkul/Product/src/Console/Commands`: the indexer and the image search
//! upload pruning.

use std::time::Instant;

use laravel::console::{Console, command};
use laravel::storage;
use laravel::stream::TryStreamExt;

use super::indexers::{FlatIndexer, InventoryIndexer, PriceIndexer};
use super::search::{SEARCH_IMAGES_DIRECTORY, SearchEngine, SearchIndexer};

/// `PruneSearchImages::LEGACY_DIRECTORY`: the folder image search uploads were kept in before they
/// were filed by day.
const LEGACY_DIRECTORY: &str = "product-search";

/// Automatically updates product price and inventory indices
#[command("indexer:index")]
pub async fn index(
    /// The indexers to run: inventory, price, flat or search.
    #[arg(long = "type")]
    r#type: Vec<String>,
    /// `full` to reindex everything, else only what is due.
    #[arg(long)]
    mode: Vec<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let start = Instant::now();

    let indexer_ids = if r#type.is_empty() {
        vec![
            String::from("inventory"),
            String::from("price"),
            String::from("flat"),
            String::from("search"),
        ]
    } else {
        r#type
    };

    let mode = mode.first().map_or("selective", String::as_str);

    for indexer_id in &indexer_ids {
        match indexer_id.as_str() {
            "search" => {
                if SearchEngine::is_external_engine_enabled().await? {
                    let search_indexer = SearchIndexer::resolve().await?;

                    if mode == "full" {
                        search_indexer.reindex_full().await?;
                    }
                }
            }
            "inventory" => {
                if mode == "full" {
                    InventoryIndexer.reindex_full().await?;
                }
            }
            "price" => {
                if mode == "full" {
                    PriceIndexer.reindex_full().await?;
                } else {
                    PriceIndexer.reindex_selective().await?;
                }
            }
            // `Flat` has no selective reindex of its own: `AbstractIndexer::reindexSelective`
            // reindexes everything.
            "flat" => FlatIndexer.reindex_full().await?,
            unknown => console.warn(format!("Unknown indexer: {unknown}")),
        }
    }

    console.success(format!(
        "The code took {:.2} seconds to complete.",
        start.elapsed().as_secs_f64()
    ));

    Ok(())
}

/// Delete the image search uploads of every day before today
#[command("search-images:prune")]
pub async fn prune_search_images(console: &mut Console) -> laravel::Result<u8> {
    let today = super::types::today().to_string();

    let mut directories: Vec<String> = storage::directories(SEARCH_IMAGES_DIRECTORY)?
        .try_collect::<Vec<String>>()
        .await?
        .into_iter()
        .filter(|directory| is_day_before(directory, &today))
        .collect();

    if storage::directory_exists(LEGACY_DIRECTORY).await? {
        directories.push(LEGACY_DIRECTORY.to_owned());
    }

    let mut failed = Vec::new();

    for directory in &directories {
        if storage::delete_directory(directory).await.is_err() {
            failed.push(directory);
        }
    }

    for directory in &failed {
        let message = format!("Could not delete the image search folder [{directory}].");

        console.error(&message);

        tracing::error!("{message}");
    }

    console.info(format!(
        "Pruned {} image search folder(s).",
        directories.len() - failed.len()
    ));

    Ok(u8::from(!failed.is_empty()))
}

/// `PruneSearchImages::isDayBefore`: whether a folder is named for a day before today.
fn is_day_before(directory: &str, today: &str) -> bool {
    let day = directory.rsplit('/').next().unwrap_or(directory);

    let is_date = day.len() == 10
        && day.chars().enumerate().all(|(index, character)| match index {
            4 | 7 => character == '-',
            _ => character.is_ascii_digit(),
        });

    is_date && day < today
}
