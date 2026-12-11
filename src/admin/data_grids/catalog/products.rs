//! Port of `Webkul\Admin\DataGrids\Catalog\ProductDataGrid`.

use laravel::db::AssertSqlSafe;
use laravel::db::{self, Builder, col};
use serde_json::{Map, Value, json};

use crate::admin::data_grids::route_action;
use crate::data_grid::{AnsweredPage, ColumnDefinition, DataGrid, Grid, GridState, MassActionDefinition};
use crate::marketing::search_synonyms::synonyms_by_query;
use crate::models::attribute::AttributeFamily;
use crate::product::search::{SearchEngine, admin_engine, format_index_name};
use crate::support::core::config::display;
use crate::support::core::elastic_search::ElasticSearch;
use crate::support::core::{self, config::is_truthy};
use crate::support::translator::{self, trans};
use crate::support::{acl, routes, storage};

/// `ProductDataGrid::TOTAL_PRECISION_THRESHOLD`.
const TOTAL_PRECISION_THRESHOLD: u64 = 40000;

/// `$itemsPerPage` of a grid.
const ITEMS_PER_PAGE: u64 = 10;

/// What the grid reads before it is processed: the family and channel options, the requested
/// channels, and the Elasticsearch page when the admin grid searches with it.
#[derive(Debug, Default)]
pub struct ProductDataGrid {
    families: Vec<Value>,
    channels: Vec<Value>,
    channel_codes: Vec<String>,
    elastic: Option<(Vec<u32>, AnsweredPage)>,
}

impl ProductDataGrid {
    pub async fn data_grid(request: &Map<String, Value>) -> laravel::Result<DataGrid> {
        let core = core::load().await?;

        let families = AttributeFamily::query()
            .order_by(AttributeFamily::id)
            .get()
            .await?
            .into_iter()
            .map(|family| json!({ "label": family.name, "value": family.id }))
            .collect();

        let channels = core
            .all_channels()
            .iter()
            .map(|channel| json!({ "label": core.channel_name(channel), "value": channel.code }))
            .collect();

        let mut grid = Self {
            families,
            channels,
            channel_codes: requested_channels(request),
            elastic: None,
        };

        if admin_engine().await? == SearchEngine::Elastic && !request.get("export").is_some_and(is_truthy) {
            grid.elastic = Some(grid.search_elastic(request).await?);
        }

        Ok(DataGrid::new(grid))
    }

    /// The Elasticsearch half of `processRequest()`: the ids of the requested page, in the order
    /// the engine returned them, and the number of products matching.
    async fn search_elastic(&self, request: &Map<String, Value>) -> laravel::Result<(Vec<u32>, AnsweredPage)> {
        let core = core::load().await?;
        let pagination = &request.get("pagination").cloned().unwrap_or(Value::Null);

        let page = php_int(&pagination["page"]).unwrap_or(1);
        let per_page = php_int(&pagination["per_page"]).unwrap_or(ITEMS_PER_PAGE as i64);

        let channel_codes = if self.channel_codes.is_empty() {
            core.all_channels().iter().map(|channel| channel.code.clone()).collect()
        } else {
            self.channel_codes.clone()
        };

        let locale = translator::locale();

        let mut index_names = Vec::with_capacity(channel_codes.len());

        for code in &channel_codes {
            let locale_code = core
                .all_channels()
                .iter()
                .find(|channel| channel.code == *code)
                .map_or_else(|| locale.clone(), |channel| core.resolve_locale_code(channel, &locale));

            index_names.push(format_index_name(code, &locale_code).await?);
        }

        let filters = elastic_filters(request.get("filters").unwrap_or(&Value::Null)).await?;

        let results = laravel::resolve::<dyn ElasticSearch>()
            .await?
            .search(json!({
                "index": index_names,
                "ignore_unavailable": true,
                "body": {
                    "from": (page * per_page) - per_page,
                    "size": per_page,
                    "stored_fields": [],
                    "query": {
                        "bool": if filters.is_empty() { json!({}) } else { Value::Object(filters) },
                    },
                    "collapse": {
                        "field": "id",
                    },
                    "aggs": {
                        "total": {
                            "cardinality": {
                                "field": "id",
                                "precision_threshold": TOTAL_PRECISION_THRESHOLD,
                            },
                        },
                    },
                    "sort": self.elastic_sort(request.get("sort").unwrap_or(&Value::Null), core.all_channels().len()),
                },
            }))
            .await?;

        let ids = results["hits"]["hits"]
            .as_array()
            .map(|hits| {
                hits.iter()
                    .map(|hit| php_int(&hit["_id"]).unwrap_or_default() as u32)
                    .collect()
            })
            .unwrap_or_default();

        let total = results["aggregations"]["total"]["value"].as_u64().unwrap_or_default();

        Ok((
            ids,
            AnsweredPage {
                total,
                per_page: u64::try_from(per_page).unwrap_or(ITEMS_PER_PAGE),
                current_page: u64::try_from(page).unwrap_or(1),
            },
        ))
    }

    /// `getElasticSort()`: the requested sortable column on the field the index holds it in,
    /// else the primary column.
    fn elastic_sort(&self, params: &Value, channel_count: usize) -> Value {
        let mut sortable = vec!["name", "sku", "price", "quantity", "product_id", "status", "type"];

        if channel_count > 1 {
            sortable.push("channel");
        }

        let sort = params["column"]
            .as_str()
            .filter(|column| sortable.contains(column))
            .unwrap_or("product_id");

        let sort = match sort {
            "name" | "sku" | "type" => format!("{sort}.keyword"),
            "attribute_family" => format!("{sort}_id"),
            "product_id" => "id".to_owned(),
            other => other.to_owned(),
        };

        let order = params["order"].as_str().unwrap_or_default().to_lowercase();
        let order = if matches!(order.as_str(), "asc" | "desc") {
            order
        } else {
            "desc".to_owned()
        };

        json!({ sort: { "order": order, "unmapped_type": "keyword" } })
    }
}

/// `(array) request()->input('filters.channel')`.
fn requested_channels(request: &Map<String, Value>) -> Vec<String> {
    match request.get("filters").and_then(|filters| filters.get("channel")) {
        Some(Value::Array(codes)) => codes.iter().map(display).collect(),
        Some(Value::Null) | None => Vec::new(),
        Some(code) => vec![display(code)],
    }
}

/// `getElasticFilters()`.
async fn elastic_filters(params: &Value) -> laravel::Result<Map<String, Value>> {
    let mut filters = Vec::new();

    for (attribute, values) in params.as_object().cloned().unwrap_or_default() {
        if matches!(attribute.as_str(), "channel" | "locale") {
            continue;
        }

        let attribute = if attribute == "all" {
            "name".to_owned()
        } else {
            attribute
        };

        filters.push(match attribute.as_str() {
            "product_id" => json!({ "terms": { "id": values } }),
            "attribute_family" => json!({ "terms": { "attribute_family_id": values } }),
            "sku" | "name" | "category_name" => text_filter(&attribute, &values).await?,
            _ => json!({ "terms": { attribute: values } }),
        });
    }

    let mut bool_query = Map::new();

    if !filters.is_empty() {
        bool_query.insert("filter".to_owned(), Value::Array(filters));
    }

    Ok(bool_query)
}

/// `getTextFilterValue()`: each value as a phrase prefix, a name on its synonyms as well.
async fn text_filter(attribute: &str, values: &Value) -> laravel::Result<Value> {
    let mut should = Vec::new();

    for value in values.as_array().cloned().unwrap_or_default() {
        let value = display(&value);

        let terms = if attribute == "name" {
            synonyms_by_query(&value).await?
        } else {
            vec![value]
        };

        for term in terms {
            should.push(json!({ "match_phrase_prefix": { attribute: term } }));
        }
    }

    Ok(if should.is_empty() {
        json!([])
    } else {
        json!({ "bool": { "should": should } })
    })
}

/// PHP's `(int)` of a request value.
fn php_int(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64().or_else(|| number.as_f64().map(|number| number as i64)),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn label(key: &str) -> String {
    trans(&format!("admin::app.catalog.products.index.datagrid.{key}"), &[])
}

/// The active and disabled options of the status column and the status mass update.
fn status_options() -> Vec<Value> {
    vec![
        json!({ "label": label("active"), "value": 1 }),
        json!({ "label": label("disable"), "value": 0 }),
    ]
}

/// `representativeRowIds($productIds)`: one flat row per product, in the app locale and the
/// requested channels.
fn representative_row_ids(channel_codes: &[String], product_ids: Option<&[u32]>) -> Builder {
    let mut query = db::table("product_flat")
        .select([db::raw!("MIN(id)")])
        .filter(col("locale").eq(translator::locale()));

    if !channel_codes.is_empty() {
        query = query.filter(col("channel").is_in(channel_codes));
    }

    if let Some(product_ids) = product_ids {
        query = query.filter(col("product_id").is_in(product_ids));
    }

    query.group_by(["product_id"])
}

impl Grid for ProductDataGrid {
    fn class(&self) -> &'static str {
        "Webkul\\Admin\\DataGrids\\Catalog\\ProductDataGrid"
    }

    fn primary_column(&self) -> &'static str {
        "product_id"
    }

    fn prepare_query_builder(&self, grid: &mut GridState) -> Builder {
        let mut query = db::table("product_flat")
            .select([
                "product_flat.locale",
                "product_flat.channel",
                "product_flat.product_id",
                "product_flat.sku",
                "product_flat.name",
                "product_flat.type",
                "product_flat.status",
                "product_flat.price",
                "product_flat.url_key",
                "product_flat.visible_individually",
                "product_flat.quantity",
                "product_flat.images_count",
                "product_flat.base_image",
                "product_flat.manage_stock",
                "product_flat.category_name",
                "product_flat.attribute_family_name as attribute_family",
            ])
            .filter(col("product_flat.locale").eq(translator::locale()));

        grid.add_filter("attribute_family", "attribute_family_id");

        match &self.elastic {
            Some((ids, _)) => {
                query = query
                    .filter(col("product_flat.id").is_in(representative_row_ids(&self.channel_codes, Some(ids))))
                    .filter(col("product_flat.product_id").is_in(ids.as_slice()));

                if !ids.is_empty() {
                    let ids = ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");

                    query = query.order_by(db::raw!(AssertSqlSafe(format!(
                        "ARRAY_POSITION(ARRAY[{ids}], product_flat.product_id)"
                    ))));
                }
            }
            None => {
                query = query.filter(col("product_flat.id").is_in(representative_row_ids(&self.channel_codes, None)));
            }
        }

        query
    }

    fn prepare_columns(&self, grid: &mut GridState) -> laravel::Result<()> {
        if self.channels.len() > 1 {
            grid.add_column(ColumnDefinition::new(json!({
                "index": "channel",
                "label": label("channel"),
                "type": "string",
                "filterable": true,
                "filterable_type": "dropdown",
                "filterable_options": self.channels,
                "sortable": true,
                "visibility": false,
            })))?;
        }

        grid.add_column(ColumnDefinition::new(json!({
            "index": "name",
            "label": label("name"),
            "type": "string",
            "searchable": true,
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "sku",
            "label": label("sku"),
            "type": "string",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "attribute_family",
            "label": label("attribute-family"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": self.families,
        })))?;

        grid.add_column(
            ColumnDefinition::new(json!({
                "index": "base_image",
                "label": label("image"),
                "type": "string",
                "exportable": false,
            }))
            .closure(|row| match row["base_image"].as_str().filter(|path| !path.is_empty()) {
                Some(path) => json!(storage::url(path)),
                None => Value::Null,
            }),
        )?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "price",
            "label": label("price"),
            "type": "decimal",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "quantity",
            "label": label("qty"),
            "type": "integer",
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "product_id",
            "label": label("id"),
            "type": "integer",
            "filterable": true,
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "status",
            "label": label("status"),
            "type": "boolean",
            "filterable": true,
            "filterable_options": status_options(),
            "sortable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "category_name",
            "label": label("category"),
            "type": "string",
            "filterable": true,
        })))?;

        grid.add_column(ColumnDefinition::new(json!({
            "index": "type",
            "label": label("type"),
            "type": "string",
            "filterable": true,
            "filterable_type": "dropdown",
            "filterable_options": crate::product::types::PRODUCT_TYPES
                .iter()
                .map(|key| json!({ "label": trans(&format!("product::app.type.{key}"), &[]), "value": key }))
                .collect::<Vec<_>>(),
            "sortable": true,
        })))?;

        Ok(())
    }

    fn prepare_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.products.copy") {
            let mut action = route_action(
                "",
                "icon-copy",
                "admin::app.catalog.products.index.datagrid.copy",
                "POST",
                "admin.catalog.products.copy",
                "product_id",
            );
            action.index = None;
            grid.add_action(action);
        }

        if acl::has_permission("catalog.products.edit") {
            let filtered_channel = self.channel_codes.first().cloned();

            let mut action = route_action(
                "",
                "icon-sort-right",
                "admin::app.catalog.products.index.datagrid.edit",
                "GET",
                "admin.catalog.products.edit",
                "product_id",
            );
            action.index = None;
            action.url = Some(crate::data_grid::Computed::closure(move |row| {
                let mut params: Vec<routes::Param> = vec![display(&row["product_id"]).into()];

                if let Some(channel) = &filtered_channel {
                    params.push(routes::Param::Named("channel".to_owned(), channel.clone()));
                }

                json!(routes::url("admin.catalog.products.edit", params).unwrap_or_default())
            }));
            grid.add_action(action);
        }

        Ok(())
    }

    fn prepare_mass_actions(&self, grid: &mut GridState) -> laravel::Result<()> {
        if acl::has_permission("catalog.products.delete") {
            grid.add_mass_action(mass_action("delete", "admin.catalog.products.mass_delete", None));
        }

        if acl::has_permission("catalog.products.edit") {
            grid.add_mass_action(mass_action(
                "update-status",
                "admin.catalog.products.mass_update",
                Some(status_options()),
            ));
        }

        Ok(())
    }

    fn answered_page(&self) -> Option<AnsweredPage> {
        self.elastic.as_ref().map(|(_, page)| *page)
    }
}

/// `addMassAction([...])` without an icon.
fn mass_action(title_key: &str, route: &str, options: Option<Vec<Value>>) -> MassActionDefinition {
    MassActionDefinition {
        icon: None,
        title: Some(label(title_key)),
        method: Some("POST".to_owned()),
        url: Some(json!(routes::url(route, vec![]).unwrap_or_default())),
        options,
    }
}
