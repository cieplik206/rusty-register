//! Port of `Webkul\Product\Services\Search\Engines\ElasticSearchEngine`: the catalog search, its
//! suggestions, price bounds and slug lookup, read from the products index of the requested
//! channel and locale.

use serde_json::{Map, Value, json};

use super::format_index_name;
use crate::attribute::attributes;
use crate::marketing::search_synonyms::synonyms_by_query;
use crate::models::attribute::Attribute;
use crate::product::listing::{amount, filled};
use crate::support::core::elastic_search::ElasticSearch;
use crate::support::core::{self, config::display};

/// The page and order `ElasticSearchEngine::search` is asked for (`$options`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchOptions {
    pub from: u64,
    pub limit: u64,
    pub sort: String,
    pub order: String,
}

/// What `ElasticSearchEngine::search` returns: the ids of the page and the number of matches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchResult {
    pub total: u64,
    pub ids: Vec<u32>,
}

/// Port of `Webkul\Product\Services\Search\Engines\ElasticSearchEngine`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ElasticSearchEngine;

/// `$results['hits']['hits'][n]['_id']` as a product id.
fn hit_id(id: &Value) -> Option<u32> {
    id.as_str()
        .and_then(|id| id.parse().ok())
        .or_else(|| id.as_u64().and_then(|id| u32::try_from(id).ok()))
}

/// `'bool' => $filters ?: new \stdClass`.
fn bool_query(filters: Map<String, Value>) -> Value {
    Value::Object(filters)
}

/// `$filters[$clause][] = $value`.
fn push(filters: &mut Map<String, Value>, clause: &str, value: Value) {
    match filters.entry(clause).or_insert_with(|| Value::Array(Vec::new())) {
        Value::Array(clauses) => clauses.push(value),
        other => *other = Value::Array(vec![value]),
    }
}

impl ElasticSearchEngine {
    /// Port of `ElasticSearchEngine::search`: the ids of the products matching the parameters, a
    /// page at a time, and how many match.
    pub async fn search(&self, params: &Map<String, Value>, options: &SearchOptions) -> laravel::Result<SearchResult> {
        let filters = self.scoped_filters(params).await?;

        let results = laravel::resolve::<dyn ElasticSearch>()
            .await?
            .search(json!({
                "index": self.get_index_name().await?,
                "ignore_unavailable": true,
                "body": {
                    "from": options.from,
                    "size": options.limit,
                    "stored_fields": [],
                    "query": {
                        "bool": bool_query(filters),
                    },
                    "sort": self.get_sort_options(options).await?,
                },
            }))
            .await?;

        Ok(SearchResult {
            total: results["hits"]["total"]["value"].as_u64().unwrap_or_default(),
            ids: results["hits"]["hits"]
                .as_array()
                .map(|hits| hits.iter().filter_map(|hit| hit_id(&hit["_id"])).collect())
                .unwrap_or_default(),
        })
    }

    /// The filters of `getFilters()`, narrowed to the category and the type when given.
    async fn scoped_filters(&self, params: &Map<String, Value>) -> laravel::Result<Map<String, Value>> {
        let mut filters = self.get_filters(params).await?;

        if filled(params, "category_id").is_some() {
            push(
                &mut filters,
                "filter",
                json!({ "term": { "category_ids": params["category_id"] } }),
            );
        }

        if filled(params, "type").is_some() {
            push(&mut filters, "filter", json!({ "term": { "type": params["type"] } }));
        }

        Ok(filters)
    }

    /// Port of `ElasticSearchEngine::getSuggestions`: the first term suggestion for the query on the
    /// product names.
    pub async fn get_suggestions(&self, query: Option<&str>) -> laravel::Result<Option<String>> {
        let Some(query) = query.filter(|query| !query.is_empty() && *query != "0") else {
            return Ok(None);
        };

        let results = laravel::resolve::<dyn ElasticSearch>()
            .await?
            .search(json!({
                "index": self.get_index_name().await?,
                "ignore_unavailable": true,
                "body": {
                    "suggest": {
                        "name_suggest": {
                            "text": query,
                            "term": {
                                "field": "name",
                                "suggest_mode": "always",
                            },
                        },
                    },
                    "size": 1,
                },
            }))
            .await?;

        Ok(results["suggest"]["name_suggest"][0]["options"][0]["text"]
            .as_str()
            .map(str::to_owned))
    }

    /// `price_{group}`: the field the current customer group's price is indexed in.
    async fn group_price_field() -> laravel::Result<String> {
        Ok(format!("price_{}", crate::customer::current_group().await?.id))
    }

    /// Runs a `size: 0` aggregation over the products matching the parameters.
    async fn aggregate(&self, params: &Map<String, Value>, name: &str, aggregation: Value) -> laravel::Result<f64> {
        let filters = self.scoped_filters(params).await?;

        let results = laravel::resolve::<dyn ElasticSearch>()
            .await?
            .search(json!({
                "index": self.get_index_name().await?,
                "ignore_unavailable": true,
                "body": {
                    "size": 0,
                    "query": {
                        "bool": bool_query(filters),
                    },
                    "aggs": {
                        name: aggregation,
                    },
                },
            }))
            .await?;

        Ok(results["aggregations"][name]["value"].as_f64().unwrap_or(0.0))
    }

    /// Port of `ElasticSearchEngine::getMaxPrice`: the highest indexed price (of the current
    /// customer group, or of another price attribute) of the matching products.
    pub async fn get_max_price(&self, params: &Map<String, Value>) -> laravel::Result<f64> {
        let attribute_code = params
            .get("attribute_code")
            .filter(|code| !code.is_null())
            .map_or_else(|| String::from("price"), display);

        let field = if attribute_code == "price" {
            Self::group_price_field().await?
        } else {
            attribute_code
        };

        self.aggregate(params, "max_price", json!({ "max": { "field": field } }))
            .await
    }

    /// Port of `ElasticSearchEngine::getMinPrice`: the lowest price of the current customer group
    /// among the matching products.
    pub async fn get_min_price(&self, params: &Map<String, Value>) -> laravel::Result<f64> {
        let field = Self::group_price_field().await?;

        self.aggregate(params, "min_price", json!({ "min": { "field": field } }))
            .await
    }

    /// Port of `ElasticSearchEngine::findBySlug`: the id of the product whose url key is exactly
    /// the slug, by a `term` query on `url_key.keyword`.
    pub async fn find_by_slug(&self, slug: &str) -> laravel::Result<Option<u32>> {
        let results = laravel::resolve::<dyn ElasticSearch>()
            .await?
            .search(json!({
                "index": self.get_index_name().await?,
                "ignore_unavailable": true,
                "body": {
                    "size": 1,
                    "stored_fields": [],
                    "query": {
                        "term": {
                            "url_key.keyword": slug,
                        },
                    },
                },
            }))
            .await?;

        Ok(hit_id(&results["hits"]["hits"][0]["_id"]).filter(|id| *id != 0))
    }

    /// Port of `ElasticSearchEngine::getIndexName`: the index of the requested channel and locale.
    pub async fn get_index_name(&self) -> laravel::Result<String> {
        let core = core::load().await?;

        format_index_name(
            &core.requested_channel_code().unwrap_or_default(),
            &core.requested_locale_code_in_requested_channel(),
        )
        .await
    }

    /// Port of `ElasticSearchEngine::getFilters`: a clause per parameter naming an attribute, the
    /// filterable and configurable ones scoring (`must`), the others filtering.
    pub async fn get_filters(&self, params: &Map<String, Value>) -> laravel::Result<Map<String, Value>> {
        let mut params = params.clone();

        if filled(&params, "query").is_some() {
            let query = params["query"].clone();
            params.insert(String::from("name"), query);
        }

        let codes: Vec<String> = params.keys().cloned().collect();
        let mut filters = Map::new();

        for attribute in attributes::find_by_codes(&codes).await? {
            let filter = self.get_filter_value(&attribute, &params).await?;

            if attribute.is_configurable || attribute.is_filterable {
                push(&mut filters, "must", json!({ "bool": { "should": filter } }));
            } else {
                push(&mut filters, "filter", filter);
            }
        }

        Ok(filters)
    }

    /// Port of `ElasticSearchEngine::getFilterValue`: the clause matching the parameter's values
    /// by the attribute's type.
    pub async fn get_filter_value(&self, attribute: &Attribute, params: &Map<String, Value>) -> laravel::Result<Value> {
        let value = params.get(&attribute.code).map(display).unwrap_or_default();
        let values: Vec<String> = value.split(',').map(str::to_owned).collect();
        let code = attribute.code.as_str();

        Ok(match attribute.r#type.as_str() {
            "boolean" => {
                let values: Vec<i64> = values.iter().map(|value| php_intval(value)).collect();

                json!({ "terms": { code: values } })
            }
            "price" => {
                let core = core::load().await?;

                let field = if code == "price" {
                    Self::group_price_field().await?
                } else {
                    code.to_owned()
                };

                let low = core.convert_to_base_price(amount(&values[0]), None).await?;
                let high = core
                    .convert_to_base_price(amount(&values[values.len() - 1]), None)
                    .await?;

                json!({ "range": { field: { "gte": low, "lte": high } } })
            }
            "text" => {
                let should: Vec<Value> = synonyms_by_query(&value)
                    .await?
                    .into_iter()
                    .map(|synonym| json!({ "match_phrase_prefix": { code: synonym } }))
                    .collect();

                if should.is_empty() {
                    json!([])
                } else {
                    json!({ "bool": { "should": should } })
                }
            }
            "select" => {
                let mut filter = vec![json!({ "terms": { code: values } })];

                if attribute.is_configurable {
                    filter.push(json!({ "terms": { format!("ca_{code}"): values } }));
                }

                Value::Array(filter)
            }
            "checkbox" | "multiselect" => json!([{ "terms": { code: values } }]),
            other => {
                return Err(laravel::Error::msg(format!("Unsupported attribute type: {other}")));
            }
        })
    }

    /// Port of `ElasticSearchEngine::getSortOptions`: random, or by the sort attribute (the current
    /// customer group's price for `price`, the unanalyzed name for `name`).
    pub async fn get_sort_options(&self, options: &SearchOptions) -> laravel::Result<Value> {
        if options.order == "rand" {
            return Ok(json!({
                "_script": {
                    "type": "number",
                    "script": "Math.random()",
                    "order": "asc",
                },
            }));
        }

        let mut sort = options.sort.clone();

        if options.sort == "price" {
            sort = Self::group_price_field().await?;
        }

        if options.sort == "name" {
            sort.push_str(".keyword");
        }

        Ok(json!({ sort: { "order": options.order } }))
    }
}

/// PHP's `intval()` of a string: its leading integer, else 0.
fn php_intval(value: &str) -> i64 {
    let trimmed = value.trim_start();
    let end = trimmed
        .char_indices()
        .take_while(|(index, character)| character.is_ascii_digit() || (*index == 0 && matches!(character, '-' | '+')))
        .last()
        .map_or(0, |(index, character)| index + character.len_utf8());

    trimmed[..end].parse().unwrap_or(0)
}
