//! Port of `Webkul\DataTransfer\Helpers\Importers\Product\Importer`, with `SKUStorage` and, in
//! [`images`], the `DownloadsImages` concern.

mod importing;
mod linking;
mod php;
mod validation;

pub mod images;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

use super::customer::loosely_equal;
use super::{Base, Row, batch_rows, pluck_text, update_batch};
use crate::attribute::attributes::family_attributes;
use crate::data_transfer::import;
use crate::events::ImportBatchIndexed;
use crate::models::attribute::{Attribute, AttributeFamily};
use crate::models::data_transfer::{Import, ImportBatch};
use crate::models::product::Product;
use crate::product::indexers::{InventoryIndexer, PriceIndexer};
use crate::product::jobs::search::IndexProducts;
use crate::product::types;
use crate::support::core;
use crate::support::core::repositories::fill;
use crate::support::translator::{self, trans};

/// The class `config('importers.products.importer')` names.
pub const CLASS: &str = "Webkul\\DataTransfer\\Helpers\\Importers\\Product\\Importer";

pub const ERROR_INVALID_TYPE: &str = "invalid_product_type";
pub const ERROR_SKU_NOT_FOUND_FOR_DELETE: &str = "sku_not_found_to_delete";
pub const ERROR_DUPLICATE_URL_KEY: &str = "duplicated_url_key";
pub const ERROR_INVALID_ATTRIBUTE_FAMILY_CODE: &str = "attribute_family_code_not_found";
pub const ERROR_SUPER_ATTRIBUTE_CODE_NOT_FOUND: &str = "super_attribute_code_not_found";
pub const ERROR_IMAGE_NOT_URL: &str = "image_not_url";
pub const ERROR_IMAGE_NOT_FILE: &str = "image_not_file";
pub const ERROR_IMAGE_NOT_FOUND: &str = "image_not_found";

/// `$messages`.
pub const MESSAGES: [(&str, &str); 8] = [
    (
        ERROR_INVALID_TYPE,
        "data_transfer::app.importers.products.validation.errors.invalid-type",
    ),
    (
        ERROR_SKU_NOT_FOUND_FOR_DELETE,
        "data_transfer::app.importers.products.validation.errors.sku-not-found",
    ),
    (
        ERROR_DUPLICATE_URL_KEY,
        "data_transfer::app.importers.products.validation.errors.duplicate-url-key",
    ),
    (
        ERROR_INVALID_ATTRIBUTE_FAMILY_CODE,
        "data_transfer::app.importers.products.validation.errors.invalid-attribute-family",
    ),
    (
        ERROR_SUPER_ATTRIBUTE_CODE_NOT_FOUND,
        "data_transfer::app.importers.products.validation.errors.super-attribute-not-found",
    ),
    (
        ERROR_IMAGE_NOT_URL,
        "data_transfer::app.importers.products.validation.errors.image-not-url",
    ),
    (
        ERROR_IMAGE_NOT_FILE,
        "data_transfer::app.importers.products.validation.errors.image-not-file",
    ),
    (
        ERROR_IMAGE_NOT_FOUND,
        "data_transfer::app.importers.products.validation.errors.image-not-found",
    ),
];

/// `$chunkedValidationSupported`.
pub const CHUNKED_VALIDATION_SUPPORTED: bool = true;

/// `fileUniqueColumns()`.
pub const FILE_UNIQUE_COLUMNS: [(&str, &str); 1] = [("url_key", ERROR_DUPLICATE_URL_KEY)];

/// `$validColumnNames` before `initAttributes()` adds every attribute's code.
const VALID_COLUMN_NAMES: [&str; 16] = [
    "locale",
    "type",
    "attribute_family_code",
    "parent_sku",
    "categories",
    "images",
    "customer_group_prices",
    "tax_category_name",
    "inventories",
    "related_skus",
    "cross_sell_skus",
    "up_sell_skus",
    "configurable_variants",
    "bundle_options",
    "associated_skus",
    "booking_options",
];

const PRODUCT_TYPE_SIMPLE: &str = "simple";
const PRODUCT_TYPE_VIRTUAL: &str = "virtual";
const PRODUCT_TYPE_DOWNLOADABLE: &str = "downloadable";
const PRODUCT_TYPE_CONFIGURABLE: &str = "configurable";
const PRODUCT_TYPE_BUNDLE: &str = "bundle";
const PRODUCT_TYPE_GROUPED: &str = "grouped";
const PRODUCT_TYPE_BOOKING: &str = "booking";

/// The product importer's state.
pub struct Products {
    /// `$attributeFamilies`.
    pub attribute_families: Vec<AttributeFamily>,
    /// `$attributes`.
    pub attributes: Vec<Attribute>,
    sku_storage: SkuStorage,
    /// `$typeFamilyAttributes`.
    type_family_attributes: HashMap<(String, String), Arc<Vec<Attribute>>>,
    /// `$typeFamilyValidationRules`.
    type_family_validation_rules: HashMap<(String, String), validation::Rules>,
    /// `$categories`: the ids of the categories of each name.
    categories: HashMap<String, Vec<u32>>,
    /// `$channels`.
    channels: Option<Vec<IdCode>>,
    /// `$customerGroups`.
    customer_groups: Option<Vec<IdCode>>,
    /// `$urlKeys`: the row and SKU that claimed each URL key, in the order they were claimed.
    url_keys: Map<String, Value>,
    /// `$checkedUrlKeys`.
    checked_url_keys: usize,
    /// `$productFlatColumns`.
    product_flat_columns: Vec<String>,
    /// `$flatColumnDefaults`.
    flat_column_defaults: Option<Map<String, Value>>,
    /// `app()->getLocale()` and `core()->getDefaultChannelCode()`, which `prepareRowForDb()`
    /// fills a row's missing locale and channel with.
    default_locale: String,
    default_channel_code: Option<String>,
}

/// A row of a table of codes (`channels`, `customer_groups`, `inventory_sources`).
#[derive(db::FromRow)]
struct IdCode {
    id: u32,
    code: Option<String>,
}

impl IdCode {
    fn has_code(&self, code: &Value) -> bool {
        loosely_equal(&self.code.clone().map_or(Value::Null, Value::String), code)
    }
}

impl Products {
    /// `__construct()`, which runs `initAttributes()`.
    pub async fn new() -> laravel::Result<Self> {
        Ok(Self {
            attribute_families: AttributeFamily::query().get().await?,
            attributes: Attribute::query().get().await?,
            sku_storage: SkuStorage::default(),
            type_family_attributes: HashMap::new(),
            type_family_validation_rules: HashMap::new(),
            categories: HashMap::new(),
            channels: None,
            customer_groups: None,
            url_keys: Map::new(),
            checked_url_keys: 0,
            product_flat_columns: Vec::new(),
            flat_column_defaults: None,
            default_locale: translator::locale(),
            default_channel_code: None,
        })
    }

    /// `$validColumnNames` with every attribute's code.
    pub fn valid_column_names(&self) -> Vec<String> {
        VALID_COLUMN_NAMES
            .iter()
            .map(|name| (*name).to_owned())
            .chain(self.attributes.iter().map(|attribute| attribute.code.clone()))
            .collect()
    }

    /// `releaseBatchMemory()`: what a batch accumulated is let go.
    pub fn release_batch_memory(&mut self) {
        self.url_keys.clear();
        self.checked_url_keys = 0;
        self.type_family_validation_rules.clear();
    }

    /// `prepareForValidation()`: `SKUStorage::init()`, with what `prepareRowForDb()` fills rows
    /// with.
    pub async fn prepare_for_validation(&mut self, _base: &Base) -> laravel::Result<()> {
        self.sku_storage.init().await?;

        self.default_locale = translator::locale();
        self.default_channel_code = core::load().await?.default_channel_code().map(str::to_owned);

        Ok(())
    }

    /// `prepareRowForDb($rowData)` after the blank values were made `null`: a row without a locale
    /// or channel gets the application's.
    pub fn prepare_row_for_db(&self, mut row: Row) -> Row {
        if row.get("locale").is_none_or(Value::is_null) {
            row.insert("locale".to_owned(), json!(self.default_locale));
        }

        if row.get("channel").is_none_or(Value::is_null) {
            row.insert("channel".to_owned(), json!(self.default_channel_code));
        }

        row
    }

    /// `indexBatch($batch)`: reindexes the inventory, prices and search documents of the batch's
    /// products and their relatives, then marks the batch indexed.
    pub async fn index_batch(&mut self, _base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let skus = pluck_text(&batch_rows(batch), "sku");

        self.sku_storage.load(&skus).await?;

        let mut type_product_ids: Vec<(String, Vec<u32>)> = Vec::new();

        for sku in &skus {
            let product = self.stored(sku)?;

            match type_product_ids
                .iter_mut()
                .find(|(r#type, _)| *r#type == product.r#type)
            {
                Some((_, ids)) => ids.push(product.id),
                None => type_product_ids.push((product.r#type.clone(), vec![product.id])),
            }
        }

        let mut ids_to_index: Vec<u32> = Vec::new();

        for (r#type, product_ids) in &type_product_ids {
            match r#type.as_str() {
                PRODUCT_TYPE_SIMPLE | PRODUCT_TYPE_VIRTUAL => {
                    ids_to_index = [product_ids.clone(), ids_to_index].concat();

                    ids_to_index.extend(parent_bundle_ids(product_ids).await?);

                    ids_to_index.extend(
                        db::table("product_grouped_products")
                            .filter(col("associated_product_id").is_in(product_ids))
                            .pluck::<u32>("product_id")
                            .await?,
                    );

                    ids_to_index.extend(
                        db::table("products")
                            .filter(col("id").is_in(product_ids))
                            .filter(col("parent_id").is_not_null())
                            .pluck::<u32>("parent_id")
                            .await?,
                    );
                }
                PRODUCT_TYPE_CONFIGURABLE => {
                    ids_to_index.extend(product_ids);

                    let variants = db::table("products")
                        .filter(col("parent_id").is_in(product_ids))
                        .pluck::<u32>("id")
                        .await?;

                    ids_to_index = [variants, ids_to_index].concat();
                }
                PRODUCT_TYPE_BUNDLE => {
                    ids_to_index.extend(product_ids);

                    let associated = bundle_option_product_ids(product_ids).await?;

                    ids_to_index = [associated, ids_to_index].concat();
                }
                PRODUCT_TYPE_GROUPED => {
                    ids_to_index.extend(product_ids);

                    let associated = db::table("product_grouped_products")
                        .filter(col("product_id").is_in(product_ids))
                        .pluck::<u32>("associated_product_id")
                        .await?;

                    ids_to_index = [associated, ids_to_index].concat();
                }
                PRODUCT_TYPE_BOOKING => ids_to_index.extend(product_ids),
                _ => {}
            }
        }

        let mut seen = HashSet::new();
        ids_to_index.retain(|id| seen.insert(*id));

        if !ids_to_index.is_empty() {
            let products = products_in_order(&ids_to_index).await?;

            InventoryIndexer.reindex_rows(&products).await?;
            PriceIndexer.reindex_rows(&products).await?;
        }

        IndexProducts {
            product_ids: ids_to_index,
        }
        .dispatch_sync()
        .await?;

        update_batch(batch, import::STATE_INDEXED, None).await?;

        ImportBatchIndexed { batch: batch.clone() }.dispatch().await?;

        Ok(())
    }

    /// `$this->attributeFamilies->where('code', $code)->first()`.
    fn family(&self, code: &Value) -> Option<&AttributeFamily> {
        self.attribute_families
            .iter()
            .find(|family| loosely_equal(&Value::String(family.code.clone()), code))
    }

    /// `$this->attributes->where('code', $code)->first()`.
    fn attribute(&self, code: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attribute| attribute.code == code)
    }

    /// `$this->skuStorage->get($sku)` where PHP reads `$product['id']` from it: a product that
    /// is not there is the warning Laravel raises.
    fn stored(&self, sku: &str) -> laravel::Result<&StoredProduct> {
        self.sku_storage.get(sku).ok_or_else(null_offset)
    }

    /// `loadUnloadedSKUs($skus)`.
    async fn load_unloaded_skus(&mut self, skus: &[String]) -> laravel::Result<()> {
        let not_loaded: Vec<String> = skus.iter().filter(|sku| !self.sku_storage.has(sku)).cloned().collect();

        if !not_loaded.is_empty() {
            self.sku_storage.load(&not_loaded).await?;
        }

        Ok(())
    }

    /// `getProductTypeFamilyAttributes($type, $attributeFamilyCode)`: the editable attributes of
    /// a new product of the type in the family (`ProductModel::make(..)->getEditableAttributes()`).
    async fn type_family_attributes(
        &mut self,
        product_type: &str,
        family_code: &str,
    ) -> laravel::Result<Arc<Vec<Attribute>>> {
        let cache_key = (product_type.to_owned(), family_code.to_owned());

        if let Some(attributes) = self.type_family_attributes.get(&cache_key) {
            return Ok(attributes.clone());
        }

        let family_id = self
            .family(&Value::String(family_code.to_owned()))
            .map(|family| family.id)
            .ok_or_else(|| null_property("id"))?;

        let skipped = types::skip_attributes(product_type);

        let attributes: Vec<Attribute> = family_attributes(Some(family_id))
            .await?
            .into_iter()
            .filter(|attribute| !skipped.contains(&attribute.code.as_str()))
            .collect();

        let attributes = Arc::new(attributes);

        self.type_family_attributes.insert(cache_key, attributes.clone());

        Ok(attributes)
    }

    /// `getCustomerGroups()`.
    async fn customer_groups(&mut self) -> laravel::Result<&[IdCode]> {
        if self.customer_groups.is_none() {
            self.customer_groups = Some(id_codes("customer_groups").await?);
        }

        Ok(self.customer_groups.as_deref().unwrap_or_default())
    }

    /// `getChannels()`.
    async fn channels(&mut self) -> laravel::Result<&[IdCode]> {
        if self.channels.is_none() {
            self.channels = Some(id_codes("channels").await?);
        }

        Ok(self.channels.as_deref().unwrap_or_default())
    }
}

/// `$repository->all()` of a table of codes.
async fn id_codes(table: &str) -> laravel::Result<Vec<IdCode>> {
    db::table(table)
        .select(["id", "code"])
        .order_by(col("id").asc())
        .get::<IdCode>()
        .await
}

/// The translated message of one of the importer's error codes.
fn message(code: &str) -> String {
    let key = MESSAGES
        .iter()
        .find(|(message_code, _)| *message_code == code)
        .map(|(_, key)| *key)
        .unwrap_or_default();

    trans(key, &[])
}

/// PHP's "Trying to access array offset on value of type null" warning, as Laravel raises it.
fn null_offset() -> laravel::Error {
    laravel::Error::msg("Trying to access array offset on value of type null")
}

/// PHP's "Attempt to read property on null" warning, as Laravel raises it.
fn null_property(property: &str) -> laravel::Error {
    laravel::Error::msg(format!("Attempt to read property \"{property}\" on null"))
}

/// `$array[$key]` of a PHP array kept as pairs in insertion order, created empty when missing.
fn entry<'a, T: Default>(items: &'a mut Vec<(String, T)>, key: &str) -> &'a mut T {
    let index = match items.iter().position(|(existing, _)| existing == key) {
        Some(index) => index,
        None => {
            items.push((key.to_owned(), T::default()));
            items.len() - 1
        }
    };

    &mut items[index].1
}

/// A row of these columns.
fn pairs(columns: &[(&str, Value)]) -> Row {
    columns
        .iter()
        .map(|(column, value)| ((*column).to_owned(), value.clone()))
        .collect()
}

/// `upsert($values, $uniqueBy)` without the columns to update: every column of the first row is
/// updated, and a model with timestamps adds `created_at` and `updated_at` to every row and
/// updates `updated_at` (Eloquent's `upsert()`, where `DB::table()` adds none).
async fn upsert(table: &str, rows: &[Row], unique_by: &[&str], timestamps: bool) -> laravel::Result<()> {
    let Some(first) = rows.first() else {
        return Ok(());
    };

    let mut update: Vec<String> = first.keys().cloned().collect();

    if timestamps && !update.iter().any(|column| column == "updated_at") {
        update.push("updated_at".to_owned());
    }

    let values: Vec<Values> = rows
        .iter()
        .map(|row| {
            let mut values = Values::new();

            if timestamps {
                for column in ["created_at", "updated_at"] {
                    if !row.contains_key(column) {
                        values = values.set(column, laravel::now());
                    }
                }
            }

            row.iter()
                .fold(values, |values, (column, value)| fill::set(values, column, value))
        })
        .collect();

    let update: Vec<&str> = update.iter().map(String::as_str).collect();

    db::table(table).upsert(values, unique_by.to_vec(), update).await?;

    Ok(())
}

/// `Importer::setImport($import)->indexData($batch)`: indexes the products the batch imported.
pub async fn index_data(import: &Import, batch: &ImportBatch) -> laravel::Result<bool> {
    let mut importer = super::Importer::make(CLASS, import.clone()).await?;

    importer.index_batch(batch).await?;

    Ok(true)
}

/// `$productRepository->whereIn('id', $ids)->orderByRaw(orderByField('id', $ids))->get()`.
async fn products_in_order(product_ids: &[u32]) -> laravel::Result<Vec<Product>> {
    let mut products = Product::query().filter(Product::id.is_in(product_ids)).get().await?;

    products.sort_by_key(|product| product_ids.iter().position(|id| *id == product.id));

    Ok(products)
}

/// The bundles whose options hold these products (`product_bundle_options` left joined with
/// `product_bundle_option_products`, filtered on the option products).
async fn parent_bundle_ids(product_ids: &[u32]) -> laravel::Result<Vec<u32>> {
    let option_ids = db::table("product_bundle_option_products")
        .filter(col("product_id").is_in(product_ids))
        .pluck::<u32>("product_bundle_option_id")
        .await?;

    if option_ids.is_empty() {
        return Ok(Vec::new());
    }

    db::table("product_bundle_options")
        .filter(col("id").is_in(option_ids))
        .pluck::<u32>("product_id")
        .await
}

/// The products the options of these bundles hold.
async fn bundle_option_product_ids(bundle_ids: &[u32]) -> laravel::Result<Vec<u32>> {
    let option_ids = db::table("product_bundle_options")
        .filter(col("product_id").is_in(bundle_ids))
        .pluck::<u32>("id")
        .await?;

    if option_ids.is_empty() {
        return Ok(Vec::new());
    }

    db::table("product_bundle_option_products")
        .filter(col("product_bundle_option_id").is_in(option_ids))
        .pluck::<u32>("product_id")
        .await
}

/// A product [`SkuStorage`] holds.
#[derive(Clone, Debug)]
pub struct StoredProduct {
    pub id: u32,
    pub r#type: String,
    pub attribute_family_id: Option<u32>,
    pub sku: String,
}

/// Port of `Webkul\DataTransfer\Helpers\Importers\Product\SKUStorage`: the products by their
/// lowercased SKU.
#[derive(Debug, Default)]
pub struct SkuStorage {
    items: HashMap<String, StoredProduct>,
}

impl SkuStorage {
    /// `init()`: every product.
    pub async fn init(&mut self) -> laravel::Result<()> {
        self.items.clear();

        self.load(&[]).await
    }

    /// `load($skus)`: the products of these SKUs, compared lowercased, or every product.
    pub async fn load(&mut self, skus: &[String]) -> laravel::Result<()> {
        let query = db::table("products").select(["id", "type", "sku", "attribute_family_id"]);

        let rows: Vec<SkuRow> = if skus.is_empty() {
            query.get().await?
        } else {
            let keys: Vec<String> = skus.iter().map(|sku| key(sku)).collect();

            query
                .filter(db::raw!("LOWER(products.sku) in ({...keys})"))
                .get()
                .await?
        };

        for row in rows {
            self.set(StoredProduct {
                id: row.id,
                r#type: row.r#type,
                attribute_family_id: row.attribute_family_id,
                sku: row.sku,
            });
        }

        Ok(())
    }

    /// `set($sku, $data)`.
    pub fn set(&mut self, product: StoredProduct) {
        self.items.insert(key(&product.sku), product);
    }

    /// `has($sku)`.
    pub fn has(&self, sku: &str) -> bool {
        self.items.contains_key(&key(sku))
    }

    /// `get($sku)`.
    pub fn get(&self, sku: &str) -> Option<&StoredProduct> {
        self.items.get(&key(sku))
    }

    /// `isEmpty()`.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[derive(db::FromRow)]
struct SkuRow {
    id: u32,
    r#type: String,
    sku: String,
    attribute_family_id: Option<u32>,
}

/// `key($sku)`: `mb_strtolower`.
fn key(sku: &str) -> String {
    sku.to_lowercase()
}
