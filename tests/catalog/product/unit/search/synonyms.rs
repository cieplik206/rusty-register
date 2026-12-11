//! `SearchSynonymRepository::getSynonymsByQuery`, which every search reads a name's synonyms from:
//! the storefront listing, the product repository, the Elasticsearch filters and the admin grid.

use app::marketing::search_synonyms::synonyms_by_query;
use app::models::marketing::SearchSynonym;
use laravel::testing::prelude::*;

async fn synonym_group(terms: &'static str) -> laravel::Result<SearchSynonym> {
    SearchSynonym::factory()
        .state(move |group, _| group.terms(terms))
        .create()
        .await
}

#[laravel::test]
async fn should_answer_the_query_first_then_each_term_of_its_groups_once_in_the_order_the_groups_were_made(
    _app: Application,
) -> laravel::Result<()> {
    synonym_group("sneakers,trainers,shoes").await?;
    synonym_group("boots,shoes,sneakers,footwear").await?;
    synonym_group("jackets,coats").await?;

    let expected = ["shoes", "sneakers", "trainers", "boots", "footwear"];

    assert_eq!(synonyms_by_query("shoes").await?, expected);
    assert_eq!(synonyms_by_query("shoes").await?, expected);

    Ok(())
}

#[laravel::test]
async fn should_answer_only_the_query_when_no_group_lists_it(_app: Application) -> laravel::Result<()> {
    synonym_group("sneakers,trainers,shoes").await?;
    synonym_group("jackets,coats").await?;

    assert_eq!(synonyms_by_query("shoe").await?, ["shoe"]);
    assert_eq!(synonyms_by_query("umbrella").await?, ["umbrella"]);

    Ok(())
}
