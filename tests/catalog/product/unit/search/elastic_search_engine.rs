//! Port of `packages/Webkul/Product/tests/Unit/Search/ElasticSearchEngineTest.php`.
//!
//! The PHP test mocks the `ElasticSearch` facade; here the search request goes through the faked
//! HTTP client, which answers it and records the query it carried.

use app::product::search::ElasticSearchEngine;
use app::support::translator;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

use super::super::url_key;
use crate::support::product::create_simple_product;

// Finding By Slug

#[laravel::test]
async fn should_find_a_product_by_its_exact_url_key_not_by_a_copy_whose_key_contains_it(
    _app: Application,
) -> laravel::Result<()> {
    let original = create_simple_product(json!({})).await?;
    let original_url_key = url_key(&original).await?;

    let copy = create_simple_product(json!({
        "url_key": {
            "text_value": format!("{original_url_key}-copy"),
            "locale": translator::locale(),
        },
    }))
    .await?;

    let http = client::fake().with(
        "*",
        json!({
            "hits": {
                "total": { "value": 1 },
                "hits": [{ "_id": original.id.to_string() }],
            },
        }),
    );

    let found = ElasticSearchEngine.find_by_slug(&original_url_key).await?;

    http.assert_sent_count(1);
    http.assert_sent(|request| request.data()["query"] == json!({ "term": { "url_key.keyword": original_url_key } }));
    assert_eq!(found, Some(original.id));
    assert_ne!(found, Some(copy.id));

    Ok(())
}

#[laravel::test]
async fn should_find_no_product_when_no_url_key_matches_exactly(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with(
        "*",
        json!({
            "hits": {
                "total": { "value": 0 },
                "hits": [],
            },
        }),
    );

    let found = ElasticSearchEngine.find_by_slug("no-such-product").await?;

    http.assert_sent_count(1);
    assert_eq!(found, None);

    Ok(())
}
