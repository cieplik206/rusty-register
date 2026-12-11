//! Port of `packages/Webkul/Marketing/src/Repositories/SearchSynonymRepository.php`.

use laravel::db;

use crate::models::marketing::SearchSynonym;

/// Port of `SearchSynonymRepository::getSynonymsByQuery`: the query first, then the terms of every
/// synonym group listing it, groups in the order they were made, each term once. A query no group
/// lists is its only synonym.
pub async fn synonyms_by_query(query: &str) -> laravel::Result<Vec<String>> {
    let groups = SearchSynonym::query()
        .filter(db::raw!("{query} = ANY(STRING_TO_ARRAY(terms, ','))"))
        .order_by(SearchSynonym::id)
        .pluck(SearchSynonym::terms)
        .await?;

    let mut synonyms = vec![query.to_owned()];

    for term in groups.iter().flat_map(|terms| terms.split(',')) {
        if !synonyms.iter().any(|synonym| synonym == term) {
            synonyms.push(term.to_owned());
        }
    }

    Ok(synonyms)
}
