//! Port of `Webkul\Product\Helpers\Indexers\ElasticSearch`: one document per product in the
//! products index of every channel and locale, written with the `_bulk` API, and the documents of
//! products gone from the catalog or from a channel removed.

use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::stream::TryStreamExt;
use serde_json::{Map, Value, json};

use super::BATCH_SIZE;
use crate::models::attribute::Attribute;
use crate::models::core::{Channel, Locale};
use crate::models::customer::CustomerGroup;
use crate::models::product::{Product, ProductAttributeValue, ProductInventory, ProductPriceIndex};
use crate::product::configurable::super_attributes_of;
use crate::product::data::{column_value, product_channel_ids};
use crate::product::search::connection;
use crate::product::search::format_index_name_with;
use crate::product::types;
use crate::support::core;
use crate::support::core::elastic_search::{ElasticSearch, is_client_response_error};
use crate::support::php;

/// `ElasticSearch::SCROLL_TIMEOUT`: how long a scroll of an index stays open between batches.
const SCROLL_TIMEOUT: &str = "1m";

/// The attributes indexed whether filterable or not.
const INDEXED_ATTRIBUTE_CODES: [&str; 8] = [
    "name",
    "status",
    "visible_individually",
    "new",
    "featured",
    "url_key",
    "short_description",
    "description",
];

/// What the document of a product is built from: the relations `reindexFull` eager loads.
struct IndexedProduct<'a> {
    product: &'a Product,
    channel_ids: Vec<u32>,
    category_ids: Vec<u32>,
    inventories: Vec<ProductInventory>,
    attribute_values: Vec<ProductAttributeValue>,
    price_indices: Vec<ProductPriceIndex>,
    /// `$product->super_attributes`, each with the variants' values (`$variant->{$code}`).
    super_attribute_values: Vec<(String, Vec<Value>)>,
    /// `getTypeInstance()->getMinimalPrice()`, read once when a group has no price index.
    minimal_price: Option<f64>,
}

/// Port of `Webkul\Product\Helpers\Indexers\ElasticSearch`, with what it reads once per run: the
/// attributes, the customer groups and the category paths of each locale.
#[derive(Default)]
pub struct ElasticSearchIndexer {
    attributes: Option<Vec<Attribute>>,
    customer_groups: Option<Vec<CustomerGroup>>,
    category_paths: HashMap<String, Vec<(u32, String)>>,
    index_prefix: Option<String>,
}

impl ElasticSearchIndexer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Port of `ElasticSearch::reindexFull`: every product, batch by batch, then the documents of
    /// products no longer in the catalog.
    pub async fn reindex_full(&mut self) -> laravel::Result<()> {
        let mut pages = Product::query().chunk_by_id(BATCH_SIZE as u64);

        while let Some(products) = pages.try_next().await? {
            self.reindex_batch(&products).await?;
        }

        self.purge_orphaned_indices().await
    }

    /// Port of `AbstractIndexer::reindexRows`: the products, batch by batch.
    pub async fn reindex_rows(&mut self, products: &[Product]) -> laravel::Result<()> {
        for batch in products.chunks(BATCH_SIZE) {
            self.reindex_batch(batch).await?;
        }

        Ok(())
    }

    /// Port of `ElasticSearch::reindexBatch`: each product's document in the index of every
    /// channel it is in, for each of the channel's locales, and its removal from the others.
    pub async fn reindex_batch(&mut self, products: &[Product]) -> laravel::Result<()> {
        let core = core::load().await?;

        let mut refresh_indices = Vec::new();
        let mut remove_indices: Vec<(String, Vec<u32>)> = Vec::new();

        for product in products {
            let mut indexed = self.load(product).await?;

            for channel in core.all_channels() {
                for locale in core.channel_locales(channel) {
                    let index_name = self.index_name(channel, locale).await?;

                    if indexed.channel_ids.contains(&channel.id) {
                        refresh_indices.push(json!({
                            "index": {
                                "_index": index_name,
                                "_id": product.id,
                            },
                        }));

                        refresh_indices.push(self.get_indices(&mut indexed, channel, locale).await?);
                    } else {
                        match remove_indices.iter_mut().find(|(name, _)| *name == index_name) {
                            Some((_, ids)) => ids.push(product.id),
                            None => remove_indices.push((index_name, vec![product.id])),
                        }
                    }
                }
            }
        }

        if !refresh_indices.is_empty() {
            laravel::resolve::<dyn ElasticSearch>()
                .await?
                .bulk(json!({ "body": refresh_indices }))
                .await?;
        }

        if !remove_indices.is_empty() {
            self.delete_indices(&remove_indices).await?;
        }

        Ok(())
    }

    /// Port of `ElasticSearch::deleteIndices`: removes each product's document from each index,
    /// ignoring a document Elasticsearch does not have (`ClientResponseException`).
    pub async fn delete_indices(&self, indices: &[(String, Vec<u32>)]) -> laravel::Result<()> {
        let elastic_search = laravel::resolve::<dyn ElasticSearch>().await?;

        for (index_name, product_ids) in indices {
            for id in product_ids {
                let deleted = elastic_search
                    .delete(json!({
                        "index": index_name,
                        "id": id,
                    }))
                    .await;

                match deleted {
                    Err(error) if !is_client_response_error(&error) => return Err(error),
                    _ => {}
                }
            }
        }

        Ok(())
    }

    /// Port of `ElasticSearch::purgeOrphanedIndices`: drops, from every channel and locale index,
    /// the documents whose product is no longer in the catalog.
    pub async fn purge_orphaned_indices(&mut self) -> laravel::Result<()> {
        let core = core::load().await?;

        for channel in core.all_channels() {
            for locale in core.channel_locales(channel) {
                let index_name = self.index_name(channel, locale).await?;

                self.purge_orphaned_index(&index_name).await?;
            }
        }

        Ok(())
    }

    /// Port of `ElasticSearch::purgeOrphanedIndex`: walks the index with a scroll, a batch of ids
    /// at a time, dropping the documents with no product behind them.
    async fn purge_orphaned_index(&self, index_name: &str) -> laravel::Result<()> {
        let elastic_search = laravel::resolve::<dyn ElasticSearch>().await?;

        let response = elastic_search
            .search(json!({
                "index": index_name,
                "scroll": SCROLL_TIMEOUT,
                "body": {
                    "size": BATCH_SIZE,
                    "stored_fields": [],
                    "query": {
                        "match_all": {},
                    },
                },
            }))
            .await;

        let mut response = match response {
            Ok(response) => response,
            Err(error) if is_client_response_error(&error) => return Ok(()),
            Err(error) => return Err(error),
        };

        while let Some(hits) = response["hits"]["hits"].as_array().filter(|hits| !hits.is_empty()) {
            let indexed_ids: Vec<u32> = hits.iter().map(|hit| php_intval(&hit["_id"])).collect();

            let existing_ids: Vec<u32> = db::table("products")
                .filter(col("id").is_in(&indexed_ids))
                .pluck("id")
                .await?;

            let orphaned_ids: Vec<u32> = indexed_ids
                .into_iter()
                .filter(|id| !existing_ids.contains(id))
                .collect();

            if !orphaned_ids.is_empty() {
                self.delete_indices(&[(index_name.to_owned(), orphaned_ids)]).await?;
            }

            response = elastic_search
                .scroll(json!({
                    "scroll_id": response["_scroll_id"],
                    "scroll": SCROLL_TIMEOUT,
                }))
                .await?;
        }

        elastic_search
            .clear_scroll(json!({ "scroll_id": response["_scroll_id"] }))
            .await?;

        Ok(())
    }

    /// Port of `ElasticSearch::getIndexName`: the index of the channel and locale.
    async fn index_name(&mut self, channel: &Channel, locale: &Locale) -> laravel::Result<String> {
        if self.index_prefix.is_none() {
            self.index_prefix = Some(connection::configured(&connection::Settings::new()).await?.index_prefix);
        }

        Ok(format_index_name_with(
            self.index_prefix.as_deref().unwrap_or_default(),
            &channel.code,
            &locale.code,
        ))
    }

    /// The relations of the product its document is built from.
    async fn load<'a>(&self, product: &'a Product) -> laravel::Result<IndexedProduct<'a>> {
        let category_ids: Vec<u32> = db::table("product_categories")
            .filter(col("product_id").eq(product.id))
            .order_by("category_id")
            .pluck("category_id")
            .await?;

        let inventories = ProductInventory::query()
            .filter(ProductInventory::product_id.eq(product.id))
            .order_by(ProductInventory::id)
            .get()
            .await?;

        let attribute_values = ProductAttributeValue::query()
            .filter(ProductAttributeValue::product_id.eq(product.id))
            .order_by(ProductAttributeValue::id)
            .get()
            .await?;

        // Outside the console PHP reloads `price_indices` for each document; they are read fresh
        // here in either case.
        let price_indices = ProductPriceIndex::query()
            .filter(ProductPriceIndex::product_id.eq(product.id))
            .order_by(ProductPriceIndex::id)
            .get()
            .await?;

        let mut super_attribute_values = Vec::new();

        let super_attributes = super_attributes_of(product).await?;

        if !super_attributes.is_empty() {
            let variants = Product::query()
                .filter(Product::parent_id.eq(product.id))
                .order_by(Product::id)
                .get()
                .await?;

            for attribute in super_attributes {
                let mut values = Vec::with_capacity(variants.len());

                for variant in &variants {
                    values.push(variant.attribute_value(&attribute.code).await?);
                }

                super_attribute_values.push((attribute.code, values));
            }
        }

        Ok(IndexedProduct {
            product,
            channel_ids: product_channel_ids(product.id).await?,
            category_ids,
            inventories,
            attribute_values,
            price_indices,
            super_attribute_values,
            minimal_price: None,
        })
    }

    /// Port of `ElasticSearch::getIndices`: the product's document in the channel and locale.
    async fn get_indices(
        &mut self,
        indexed: &mut IndexedProduct<'_>,
        channel: &Channel,
        locale: &Locale,
    ) -> laravel::Result<Value> {
        let product = indexed.product;
        let mut properties = Map::new();

        properties.insert(String::from("id"), json!(product.id));
        properties.insert(String::from("type"), json!(product.r#type));
        properties.insert(String::from("sku"), json!(product.sku));
        properties.insert(String::from("attribute_family_id"), json!(product.attribute_family_id));
        properties.insert(String::from("category_ids"), json!(indexed.category_ids));
        properties.insert(
            String::from("category_name"),
            json!(self.get_category_names(&indexed.category_ids, &locale.code).await?),
        );
        properties.insert(String::from("created_at"), carbon_json(product.created_at));
        properties.insert(
            String::from("quantity"),
            if indexed.inventories.is_empty() {
                Value::Null
            } else {
                json!(
                    indexed
                        .inventories
                        .iter()
                        .map(|inventory| i64::from(inventory.qty))
                        .sum::<i64>()
                )
            },
        );

        // `array_merge($properties, $this->product->additional ?? [])`.
        match &product.additional {
            Some(Value::Object(additional)) => {
                for (key, value) in additional {
                    properties.insert(key.clone(), value.clone());
                }
            }
            Some(Value::Array(additional)) => {
                for (key, value) in additional.iter().enumerate() {
                    properties.insert(key.to_string(), value.clone());
                }
            }
            _ => {}
        }

        let attributes = self.get_attributes().await?.to_vec();
        let customer_groups = self.get_customer_groups().await?.to_vec();

        for attribute in &attributes {
            let attribute_value = get_attribute_value(&indexed.attribute_values, attribute, channel, locale);

            if attribute.code == "price" {
                let price = attribute_value
                    .and_then(|value| value.float_value.as_ref())
                    .and_then(|price| price.to_f64())
                    .unwrap_or(0.0);

                properties.insert(attribute.code.clone(), json!(price));

                for customer_group in &customer_groups {
                    let price_index = indexed.price_indices.iter().find(|index| {
                        index.channel_id == channel.id && index.customer_group_id == Some(customer_group.id)
                    });

                    let group_price = match price_index {
                        Some(price_index) => price_index.min_price.to_f64().unwrap_or(0.0),
                        None => match indexed.minimal_price {
                            Some(price) => price,
                            None => {
                                let price = types::minimal_price(product).await?;
                                indexed.minimal_price = Some(price);
                                price
                            }
                        },
                    };

                    properties.insert(format!("{}_{}", attribute.code, customer_group.id), json!(group_price));
                }
            } else if attribute.r#type == "boolean" {
                let value = match attribute_value.and_then(|value| value.boolean_value) {
                    Some(value) => i64::from(value),
                    None => attribute.default_value.map_or(0, i64::from),
                };

                properties.insert(attribute.code.clone(), json!(value));
            } else if matches!(attribute.r#type.as_str(), "checkbox" | "multiselect") {
                let raw_value = attribute_value
                    .and_then(|value| value.text_value.as_deref())
                    .filter(|value| !value.is_empty() && *value != "0");

                let values: Vec<&str> =
                    raw_value.map_or_else(Vec::new, |value| value.split(',').map(str::trim).collect());

                properties.insert(attribute.code.clone(), json!(values));
            } else {
                let value = attribute_value.map(|value| php_string(value, attribute));

                properties.insert(
                    attribute.code.clone(),
                    json!(php::strip_tags(value.as_deref().unwrap_or_default())),
                );
            }
        }

        for (code, values) in &indexed.super_attribute_values {
            if values.is_empty() {
                continue;
            }

            properties.insert(format!("ca_{code}"), Value::Array(values.clone()));
        }

        Ok(Value::Object(properties))
    }

    /// Port of `ElasticSearch::getCategoryNames`: the categories the product sits in, each read as
    /// the chain of ancestors leading down to it, in tree order.
    async fn get_category_names(&mut self, category_ids: &[u32], locale: &str) -> laravel::Result<Vec<String>> {
        if !self.category_paths.contains_key(locale) {
            let paths = crate::category::category_paths(Some(locale)).await?;
            self.category_paths.insert(locale.to_owned(), paths);
        }

        Ok(self.category_paths[locale]
            .iter()
            .filter(|(id, _)| category_ids.contains(id))
            .map(|(_, path)| path.clone())
            .collect())
    }

    /// Port of `ElasticSearch::getAttributes`: the attributes indexed, the filterable ones and a
    /// few the storefront and the admin grid search by.
    async fn get_attributes(&mut self) -> laravel::Result<&[Attribute]> {
        if self.attributes.is_none() {
            self.attributes = Some(
                Attribute::query()
                    .filter(Attribute::code.is_in(INDEXED_ATTRIBUTE_CODES) | Attribute::is_filterable.eq(true))
                    .order_by(Attribute::id)
                    .get()
                    .await?,
            );
        }

        Ok(self.attributes.as_deref().unwrap_or_default())
    }

    /// Port of `ElasticSearch::getCustomerGroups`.
    async fn get_customer_groups(&mut self) -> laravel::Result<&[CustomerGroup]> {
        if self.customer_groups.is_none() {
            self.customer_groups = Some(CustomerGroup::query().order_by(CustomerGroup::id).get().await?);
        }

        Ok(self.customer_groups.as_deref().unwrap_or_default())
    }
}

/// Port of `ElasticSearch::getAttributeValue`: the product's value of the attribute in the channel
/// and locale it is kept per, without falling back to another.
fn get_attribute_value<'a>(
    values: &'a [ProductAttributeValue],
    attribute: &Attribute,
    channel: &Channel,
    locale: &Locale,
) -> Option<&'a ProductAttributeValue> {
    values
        .iter()
        .filter(|value| value.attribute_id == attribute.id)
        .find(|value| {
            (!attribute.value_per_channel || value.channel.as_deref() == Some(channel.code.as_str()))
                && (!attribute.value_per_locale || value.locale.as_deref() == Some(locale.code.as_str()))
        })
}

/// `$attributeValue->{$attribute->column_name}` as PHP reads it from the database and casts it to
/// a string: decimals keep their scale, booleans are `1` or empty.
fn php_string(value: &ProductAttributeValue, attribute: &Attribute) -> String {
    let column = attribute.column_name();

    if column == "float_value" {
        return value.float_value.as_ref().map(ToString::to_string).unwrap_or_default();
    }

    match column_value(value, column) {
        Value::Null | Value::Bool(false) => String::new(),
        Value::Bool(true) => String::from("1"),
        Value::String(text) => text,
        other => other.to_string(),
    }
}

/// A model timestamp as Carbon serializes it to JSON (`2024-01-31T10:00:00.000000Z`).
fn carbon_json(timestamp: Option<laravel::time::Timestamp>) -> Value {
    match timestamp.and_then(|timestamp| timestamp.in_tz("UTC").ok()) {
        Some(utc) => json!(utc.strftime("%Y-%m-%dT%H:%M:%S.%6fZ").to_string()),
        None => Value::Null,
    }
}

/// `intval($hit['_id'])`.
fn php_intval(id: &Value) -> u32 {
    match id {
        Value::Number(id) => id.as_u64().and_then(|id| u32::try_from(id).ok()).unwrap_or(0),
        Value::String(id) => {
            let digits: String = id.trim_start().chars().take_while(char::is_ascii_digit).collect();

            digits.parse().unwrap_or(0)
        }
        _ => 0,
    }
}
