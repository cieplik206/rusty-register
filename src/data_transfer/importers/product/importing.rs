//! `importBatch()`: a batch's products deleted, or saved with their channels, prices,
//! categories, attribute values, inventories, images and flat rows.

use laravel::db::{self, Values, col};
use laravel::storage;
use serde_json::{Map, Value, json};

use super::images::{self, ResolvedImage};
use super::php::{self, parse_options};
use super::{
    Base, Products, Row, SkuRow, StoredProduct, batch_rows, entry, null_offset, null_property, pairs, pluck_text,
    upsert,
};
use crate::data_transfer::import::{IMAGE_SOURCE_URL, STATE_PROCESSED};
use crate::data_transfer::importers::summary;
use crate::data_transfer::source::php_string;
use crate::models::data_transfer::{Import, ImportBatch};
use crate::product::indexers::FlatIndexer;
use crate::product::jobs::search::DeleteProducts;
use crate::product::media_variants;
use crate::support::core::repositories::RepositoryEntityDeleted;

const PRODUCT_REPOSITORY: &str = "Webkul\\Product\\Repositories\\ProductRepository";

/// `Attribute::$attributeTypeFields`, each column once, in the order `array_fill_keys()` keeps.
pub(super) const ATTRIBUTE_TYPE_COLUMNS: [&str; 6] = [
    "text_value",
    "float_value",
    "boolean_value",
    "integer_value",
    "datetime_value",
    "date_value",
];

/// What `saveProductsData()` collects from the batch's rows before it saves them.
#[derive(Default)]
struct Prepared {
    /// `$products['update']`, by the stored SKU.
    updates: Vec<(String, Row)>,
    /// `$products['insert']`, by the lowercased SKU.
    inserts: Vec<(String, Row)>,
    channels: Vec<(String, Vec<u32>)>,
    customer_group_prices: Vec<(String, Vec<Row>)>,
    categories: Vec<(String, Vec<u32>)>,
    attribute_values: Vec<(String, Vec<Row>)>,
    inventories: Vec<(String, Vec<(String, String)>)>,
    images: Vec<(String, Vec<ResolvedImage>)>,
    flat: Vec<Row>,
}

impl Products {
    /// `importBatch($batch)`.
    pub async fn import_batch(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        if base.is_delete() {
            self.delete_products(base, batch).await?;
        } else {
            self.save_products_data(base, batch).await?;
        }

        super::update_batch(batch, STATE_PROCESSED, Some(summary(base))).await
    }

    /// `deleteProducts($batch)`: the batch's products that exist, with their image folders and
    /// search documents.
    async fn delete_products(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.sku_storage.load(&pluck_text(&rows, "sku")).await?;

        let mut ids: Vec<u32> = Vec::new();

        for row in &rows {
            if let Some(product) = self.sku_storage.get(&php::text(row, "sku")?)
                && !ids.contains(&product.id)
            {
                ids.push(product.id);
            }
        }

        base.deleted_items_count = ids.len() as i64;

        crate::product::repository::delete_products(&ids).await?;

        RepositoryEntityDeleted {
            repository: PRODUCT_REPOSITORY,
            id: 0,
        }
        .dispatch()
        .await?;

        for id in &ids {
            let directory = format!("products/{id}");

            if !storage::directory_exists(&directory).await? {
                continue;
            }

            storage::delete_directory(&directory).await?;
        }

        DeleteProducts { product_ids: ids }.dispatch_sync().await?;

        Ok(())
    }

    /// `saveProductsData($batch)`: every row prepared, then each kind of data saved.
    async fn save_products_data(&mut self, base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.sku_storage.load(&pluck_text(&rows, "sku")).await?;

        let import = base.import.clone();
        let mut prepared = Prepared::default();

        for row in &rows {
            self.prepare_products(row, &mut prepared)?;
            self.prepare_channels(row, &mut prepared.channels).await?;
            self.prepare_customer_group_prices(row, &mut prepared.customer_group_prices)
                .await?;
            self.prepare_categories(row, &mut prepared.categories).await?;
            self.prepare_attribute_values(row, &mut prepared.attribute_values)
                .await?;
            prepare_inventories(row, &mut prepared.inventories)?;
            prepare_images(&import, row, &mut prepared.images).await?;
            self.prepare_flat_data(row, &mut prepared.flat).await?;
        }

        self.save_products(base, &prepared).await?;
        self.save_channels(&prepared.channels).await?;
        self.save_customer_group_prices(&prepared.customer_group_prices).await?;
        self.save_categories(&prepared.categories).await?;
        self.save_attribute_values(&prepared.attribute_values).await?;
        self.save_inventories(&prepared.inventories).await?;
        self.save_images(&prepared.images).await?;
        self.save_flat_data(&prepared.flat).await
    }

    /// `prepareProducts($rowData, $products)`: a product that exists is updated, a new one
    /// inserted.
    fn prepare_products(&self, row: &Row, prepared: &mut Prepared) -> laravel::Result<()> {
        let family_id = self
            .family(php::key(row, "attribute_family_code")?)
            .map(|family| family.id)
            .ok_or_else(|| null_property("id"))?;

        let sku = php::text(row, "sku")?;

        if let Some(stored) = self.sku_storage.get(&sku) {
            let mut product = Row::new();
            product.insert("type".to_owned(), php::key(row, "type")?.clone());
            product.insert("sku".to_owned(), json!(stored.sku));
            product.insert("attribute_family_id".to_owned(), json!(family_id));

            *entry(&mut prepared.updates, &stored.sku) = product;
        } else {
            let mut product = Row::new();
            product.insert("type".to_owned(), php::key(row, "type")?.clone());
            product.insert("sku".to_owned(), php::key(row, "sku")?.clone());
            product.insert("attribute_family_id".to_owned(), json!(family_id));

            // `$rowData['created_at'] ?? now()`: `saveProducts()` stamps the rows without one.
            for column in ["created_at", "updated_at"] {
                if let Some(value) = row.get(column).filter(|value| !value.is_null()) {
                    product.insert(column.to_owned(), value.clone());
                }
            }

            *entry(&mut prepared.inserts, &sku.to_lowercase()) = product;
        }

        Ok(())
    }

    /// `saveProducts($products)`: the existing products upserted by SKU, the new ones inserted
    /// and stored for the steps after.
    async fn save_products(&mut self, base: &mut Base, prepared: &Prepared) -> laravel::Result<()> {
        if !prepared.updates.is_empty() {
            base.updated_items_count += prepared.updates.len() as i64;

            let rows: Vec<Row> = prepared.updates.iter().map(|(_, row)| row.clone()).collect();

            upsert("products", &rows, &["sku"], true).await?;
        }

        if !prepared.inserts.is_empty() {
            base.created_items_count += prepared.inserts.len() as i64;

            let rows: Vec<Values> = prepared
                .inserts
                .iter()
                .map(|(_, row)| {
                    let mut values = Values::new();

                    for column in ["created_at", "updated_at"] {
                        if !row.contains_key(column) {
                            values = values.set(column, laravel::now());
                        }
                    }

                    row.iter().fold(values, |values, (column, value)| {
                        crate::support::core::repositories::fill::set(values, column, value)
                    })
                })
                .collect();

            db::table("products").insert(rows).await?;

            let skus: Vec<String> = prepared
                .inserts
                .iter()
                .map(|(_, row)| php_string(&row["sku"]))
                .collect();

            let products = db::table("products")
                .select(["id", "type", "sku", "attribute_family_id"])
                .filter(col("sku").is_in(&skus))
                .get::<SkuRow>()
                .await?;

            for product in products {
                self.sku_storage.set(StoredProduct {
                    id: product.id,
                    r#type: product.r#type,
                    attribute_family_id: product.attribute_family_id,
                    sku: product.sku,
                });
            }
        }

        Ok(())
    }

    /// `prepareChannels($rowData, $channels)`.
    async fn prepare_channels(&mut self, row: &Row, channels: &mut Vec<(String, Vec<u32>)>) -> laravel::Result<()> {
        let code = php::key(row, "channel")?.clone();
        let sku = php::text(row, "sku")?;

        let channel_id = self
            .channels()
            .await?
            .iter()
            .find(|channel| channel.has_code(&code))
            .map(|channel| channel.id)
            .ok_or_else(|| null_property("id"))?;

        entry(channels, &sku).push(channel_id);

        Ok(())
    }

    /// `saveChannels($channels)`.
    async fn save_channels(&self, channels: &[(String, Vec<u32>)]) -> laravel::Result<()> {
        let mut rows = Vec::new();

        for (sku, channel_ids) in channels {
            let product = self.stored(sku)?;
            let mut seen = Vec::new();

            for channel_id in channel_ids {
                if seen.contains(channel_id) {
                    continue;
                }

                seen.push(*channel_id);

                rows.push(pairs(&[
                    ("product_id", json!(product.id)),
                    ("channel_id", json!(channel_id)),
                ]));
            }
        }

        upsert("product_channels", &rows, &["product_id", "channel_id"], false).await
    }

    /// `prepareCustomerGroupPrices($rowData, $customerGroupPrices)`.
    async fn prepare_customer_group_prices(
        &mut self,
        row: &Row,
        prices: &mut Vec<(String, Vec<Row>)>,
    ) -> laravel::Result<()> {
        if php::is_empty(row, "customer_group_prices") {
            return Ok(());
        }

        let text = php::text(row, "customer_group_prices")?;
        let sku = php::text(row, "sku")?;
        let groups = self.customer_groups().await?;

        for price in text.split('|') {
            let attributes = parse_options(price);
            let value = |key: &str| attributes.get(key).cloned().ok_or_else(|| php::undefined_key(key));

            let qty = value("qty")?;
            let value_type = value("type")?;
            let amount = value("price")?;
            let group = value("group")?;

            let group_id = groups
                .iter()
                .find(|customer_group| customer_group.has_code(&group))
                .map(|customer_group| customer_group.id);

            entry(prices, &sku).push(pairs(&[
                ("qty", qty),
                ("value_type", value_type),
                ("value", amount),
                ("customer_group_id", json!(group_id)),
            ]));
        }

        Ok(())
    }

    /// `saveCustomerGroupPrices($customerGroupPrices)`: upserted by `qty|product|group`.
    async fn save_customer_group_prices(&self, prices: &[(String, Vec<Row>)]) -> laravel::Result<()> {
        let mut rows: Vec<(String, Row)> = Vec::new();

        for (sku, sku_prices) in prices {
            for price in sku_prices {
                let product = self.stored(sku)?;

                let mut price = price.clone();
                price.insert("product_id".to_owned(), json!(product.id));

                let unique_id = php::filter_join(&[
                    price["qty"].clone(),
                    price["product_id"].clone(),
                    price["customer_group_id"].clone(),
                ]);

                price.insert("unique_id".to_owned(), json!(unique_id));

                *entry(&mut rows, &unique_id) = price;
            }
        }

        let rows: Vec<Row> = rows.into_iter().map(|(_, row)| row).collect();

        upsert("product_customer_group_prices", &rows, &["unique_id"], true).await
    }

    /// `prepareCategories($rowData, $categories)`: the categories of each `/` separated name,
    /// looked up once.
    async fn prepare_categories(&mut self, row: &Row, categories: &mut Vec<(String, Vec<u32>)>) -> laravel::Result<()> {
        if php::is_empty(row, "categories") {
            return Ok(());
        }

        let sku = php::text(row, "sku")?;
        let mut category_ids = Vec::new();

        for name in php::text_or_empty(row, "categories").split('/') {
            if !self.categories.contains_key(name) {
                let ids = db::table("categories")
                    .filter(
                        col("id").is_in(
                            db::table("category_translations")
                                .filter(col("name").eq(name))
                                .select(["category_id"]),
                        ),
                    )
                    .pluck::<u32>("id")
                    .await?;

                self.categories.insert(name.to_owned(), ids);
            }

            category_ids.extend(self.categories[name].iter().copied());
        }

        *entry(categories, &sku) = category_ids;

        Ok(())
    }

    /// `saveCategories($categories)`.
    async fn save_categories(&self, categories: &[(String, Vec<u32>)]) -> laravel::Result<()> {
        if categories.is_empty() {
            return Ok(());
        }

        let mut rows = Vec::new();

        for (sku, category_ids) in categories {
            for category_id in category_ids {
                let product = self.stored(sku)?;

                rows.push(pairs(&[
                    ("product_id", json!(product.id)),
                    ("category_id", json!(category_id)),
                ]));
            }
        }

        upsert("product_categories", &rows, &["product_id", "category_id"], false).await
    }

    /// `prepareAttributeValues($rowData, $attributeValues)`: each value the row gives one of its
    /// type's and family's attributes, in the attribute's column.
    async fn prepare_attribute_values(
        &mut self,
        row: &Row,
        values: &mut Vec<(String, Vec<Row>)>,
    ) -> laravel::Result<()> {
        let family_attributes = self
            .type_family_attributes(&php::text(row, "type")?, &php::text(row, "attribute_family_code")?)
            .await?;

        for (code, value) in row {
            if value.is_null() {
                continue;
            }

            let Some(attribute) = family_attributes.iter().find(|attribute| attribute.code == *code) else {
                continue;
            };

            let mut attribute_value: Row = ATTRIBUTE_TYPE_COLUMNS
                .iter()
                .map(|column| ((*column).to_owned(), Value::Null))
                .collect();

            attribute_value.insert("attribute_id".to_owned(), json!(attribute.id));
            attribute_value.insert(attribute.column_name().to_owned(), value.clone());
            attribute_value.insert(
                "channel".to_owned(),
                if attribute.value_per_channel {
                    php::key(row, "channel")?.clone()
                } else {
                    Value::Null
                },
            );
            attribute_value.insert(
                "locale".to_owned(),
                if attribute.value_per_locale {
                    php::key(row, "locale")?.clone()
                } else {
                    Value::Null
                },
            );

            entry(values, &php::text(row, "sku")?).push(attribute_value);
        }

        Ok(())
    }

    /// `saveAttributeValues($attributeValues)`: upserted by `channel|locale|product|attribute`.
    async fn save_attribute_values(&self, values: &[(String, Vec<Row>)]) -> laravel::Result<()> {
        let mut rows: Vec<(String, Row)> = Vec::new();

        for (sku, sku_values) in values {
            for value in sku_values {
                let product = self.stored(sku)?;

                let mut value = value.clone();
                value.insert("product_id".to_owned(), json!(product.id));

                let unique_id = php::filter_join(&[
                    value["channel"].clone(),
                    value["locale"].clone(),
                    value["product_id"].clone(),
                    value["attribute_id"].clone(),
                ]);

                value.insert("unique_id".to_owned(), json!(unique_id));

                *entry(&mut rows, &unique_id) = value;
            }
        }

        let rows: Vec<Row> = rows.into_iter().map(|(_, row)| row).collect();

        upsert("product_attribute_values", &rows, &["unique_id"], false).await
    }

    /// `saveInventories($inventories)`: the quantity in each inventory source that exists.
    async fn save_inventories(&self, inventories: &[(String, Vec<(String, String)>)]) -> laravel::Result<()> {
        if inventories.is_empty() {
            return Ok(());
        }

        let codes: Vec<String> = inventories
            .iter()
            .flat_map(|(_, sources)| sources.iter().map(|(source, _)| source.clone()))
            .collect();

        let sources = db::table("inventory_sources")
            .select(["id", "code"])
            .filter(col("code").is_in(&codes))
            .get::<super::IdCode>()
            .await?;

        let mut rows = Vec::new();

        for (sku, sku_inventories) in inventories {
            let product = self.sku_storage.get(sku);

            for (source, qty) in sku_inventories {
                let Some(inventory_source) = sources
                    .iter()
                    .find(|inventory_source| inventory_source.has_code(&json!(source)))
                else {
                    continue;
                };

                let product = product.ok_or_else(null_offset)?;

                rows.push(pairs(&[
                    ("inventory_source_id", json!(inventory_source.id)),
                    ("product_id", json!(product.id)),
                    ("qty", json!(qty)),
                    ("vendor_id", json!(0)),
                ]));
            }
        }

        upsert(
            "product_inventories",
            &rows,
            &["product_id", "inventory_source_id", "vendor_id"],
            false,
        )
        .await
    }

    /// `saveImages($imagesData)`: the products' gallery replaced with the imported sources, then queued for conversion.
    async fn save_images(&self, images: &[(String, Vec<ResolvedImage>)]) -> laravel::Result<()> {
        if images.is_empty() {
            return Ok(());
        }

        let mut product_ids = Vec::new();

        for (sku, sku_images) in images {
            if sku_images.is_empty() {
                continue;
            }

            product_ids.push(self.stored(sku)?.id);
        }

        if !product_ids.is_empty() {
            let existing = db::table("product_images")
                .filter(col("type").eq("images"))
                .filter(col("product_id").is_in(&product_ids))
                .select(["id", "path"])
                .get::<(u32, String)>()
                .await?;

            for (id, path) in existing {
                media_variants::forget(id).await?;
                crate::product::product_media::delete_after_commit(path).await?;
            }

            db::table("product_images")
                .filter(col("type").eq("images"))
                .filter(col("product_id").is_in(&product_ids))
                .delete()
                .await?;
        }

        for (sku, sku_images) in images {
            let product = self.stored(sku)?;
            for (index, image) in sku_images.iter().enumerate() {
                let contents = image.read().await?;
                let extension = media_variants::source_extension(&contents)?;
                let path = format!("products/{}/{}.{extension}", product.id, laravel::str::random(40));
                storage::put(&path, contents).await?;
                let id = db::table("product_images")
                    .insert_get_id(
                        Values::new()
                            .set("type", "images")
                            .set("path", path)
                            .set("product_id", product.id)
                            .set("position", (index + 1) as i64),
                        "id",
                    )
                    .await?;
                media_variants::enqueue(u32::try_from(id).map_err(|e| laravel::Error::msg(e.to_string()))?).await?;
            }
        }

        Ok(())
    }

    /// `prepareFlatData($rowData, $flatData)`: a `product_flat` row of the row's values, else
    /// the attributes' defaults.
    async fn prepare_flat_data(&mut self, row: &Row, flat: &mut Vec<Row>) -> laravel::Result<()> {
        let columns = self.product_flat_columns().await?;
        let defaults = self.flat_column_defaults().await?;

        let mut data = Row::new();

        for column in columns {
            if matches!(column.as_str(), "id" | "created_at" | "updated_at") {
                continue;
            }

            let value = row
                .get(&column)
                .filter(|value| !value.is_null())
                .or_else(|| defaults.get(&column).filter(|value| !value.is_null()))
                .cloned()
                .unwrap_or(Value::Null);

            data.insert(column, value);
        }

        data.insert("locale".to_owned(), php::key(row, "locale")?.clone());
        data.insert("channel".to_owned(), php::key(row, "channel")?.clone());

        flat.push(data);

        Ok(())
    }

    /// `getProductFlatColumns()`: `Schema::getColumnListing('product_flat')`.
    async fn product_flat_columns(&mut self) -> laravel::Result<Vec<String>> {
        if self.product_flat_columns.is_empty() {
            self.product_flat_columns = db::default_connection()?
                .schema()
                .columns("product_flat")
                .await?
                .into_iter()
                .map(|column| column.name)
                .collect();
        }

        Ok(self.product_flat_columns.clone())
    }

    /// `getFlatColumnDefaults()`: the default value of each attribute with a flat column.
    async fn flat_column_defaults(&mut self) -> laravel::Result<Map<String, Value>> {
        if let Some(defaults) = &self.flat_column_defaults {
            return Ok(defaults.clone());
        }

        let columns = self.product_flat_columns().await?;

        let defaults: Map<String, Value> = self
            .attributes
            .iter()
            .filter(|attribute| attribute.default_value.is_some() && columns.contains(&attribute.code))
            .map(|attribute| (attribute.code.clone(), json!(attribute.default_value)))
            .collect();

        self.flat_column_defaults = Some(defaults.clone());

        Ok(defaults)
    }

    /// `saveFlatData($flatData)`: the flat rows upserted by product, channel and locale, then
    /// their derived columns refreshed.
    async fn save_flat_data(&self, flat: &[Row]) -> laravel::Result<()> {
        let mut rows = Vec::new();
        let mut product_ids: Vec<u32> = Vec::new();

        for attributes in flat {
            let product = self.stored(&php_string(attributes.get("sku").unwrap_or(&Value::Null)))?;

            let mut row = attributes.clone();
            row.insert("product_id".to_owned(), json!(product.id));
            row.insert("attribute_family_id".to_owned(), json!(product.attribute_family_id));
            rows.push(row);

            if !product_ids.contains(&product.id) {
                product_ids.push(product.id);
            }
        }

        upsert("product_flat", &rows, &["product_id", "channel", "locale"], true).await?;

        FlatIndexer.refresh_derived_columns(&product_ids).await
    }
}

/// `prepareInventories($rowData, $inventories)`: `source=qty` pairs.
fn prepare_inventories(row: &Row, inventories: &mut Vec<(String, Vec<(String, String)>)>) -> laravel::Result<()> {
    if php::is_empty(row, "inventories") {
        return Ok(());
    }

    let sku = php::text(row, "sku")?;
    let sku_inventories = entry(inventories, &sku);

    sku_inventories.clear();

    for inventory_source in php::text_or_empty(row, "inventories").split(',') {
        let mut parts = inventory_source.split('=');
        let source = parts.next().unwrap_or_default();
        let qty = parts.next().ok_or_else(|| php::undefined_key("1"))?;

        sku_inventories.push((source.to_owned(), qty.to_owned()));
    }

    Ok(())
}

/// `prepareImages($rowData, $imagesData)`: the row's images that can be found.
async fn prepare_images(
    import: &Import,
    row: &Row,
    images_data: &mut Vec<(String, Vec<ResolvedImage>)>,
) -> laravel::Result<()> {
    if php::is_empty(row, "images") {
        return Ok(());
    }

    let sku = php::text(row, "sku")?;

    entry(images_data, &sku).clear();

    let names = php::text(row, "images")?;

    let manifest = if import.image_source == IMAGE_SOURCE_URL {
        images::read_image_manifest(import).await?.unwrap_or_default()
    } else {
        Map::new()
    };

    for image in names.split(',').map(php::trim) {
        if let Some(resolved) = images::resolve_image(import, image, &manifest).await? {
            entry(images_data, &sku).push(resolved);
        }
    }

    Ok(())
}
