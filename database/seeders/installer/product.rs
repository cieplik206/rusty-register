//! `ProductTableSeeder`: the sample products `bagisto:install` seeds on request.

use std::collections::HashSet;

use laravel::db::{self, Values, col};
use laravel::str;
use laravel::time::{Dates, ToSpan};
use serde_json::{Map, Value, json};

use super::{InstallParameters, category, disk, shop, store_image, sync_sequences};
use crate::models::attribute::Attribute;
use crate::product::data::sql_value;

/// `Y-m-d H:i:s`.
const DATETIME: &str = "%Y-%m-%d %H:%M:%S";

/// `CHUNK_SIZE`: the most rows one `INSERT` carries, to stay within the database's placeholder limit.
const CHUNK_SIZE: usize = 500;

/// The tables this seeder fills with explicit ids, whose PostgreSQL sequences it advances (the PHP
/// seeder syncs every sequence of the schema).
const SEQUENCED_TABLES: [&str; 18] = [
    "attribute_families",
    "attributes",
    "attribute_groups",
    "attribute_options",
    "categories",
    "theme_sections",
    "products",
    "product_bundle_options",
    "product_bundle_option_products",
    "product_downloadable_links",
    "product_downloadable_samples",
    "booking_products",
    "booking_product_default_slots",
    "booking_product_appointment_slots",
    "booking_product_rental_slots",
    "booking_product_table_slots",
    "booking_product_event_tickets",
    "product_images",
];

/// `SELECT_ATTRIBUTE_CODES`: the select attributes a sample product may carry an option of.
const SELECT_ATTRIBUTE_CODES: [&str; 9] = [
    "color",
    "size",
    "brand",
    "select_age_group",
    "waist_size_male_and_female",
    "neck",
    "sleeve",
    "select_size_female_footwear",
    "select_size_male_footwear",
];

/// `SKIP_ATTRIBUTES`: the product data that is not an attribute value.
const SKIP_ATTRIBUTES: [&str; 8] = [
    "product_id",
    "parent_id",
    "type",
    "attribute_family_id",
    "locale",
    "channel",
    "created_at",
    "updated_at",
];

/// `LOCALE_SPECIFIC_ATTRIBUTES`: the attributes seeded for every allowed locale.
const LOCALE_SPECIFIC_ATTRIBUTES: [&str; 7] = [
    "name",
    "url_key",
    "short_description",
    "description",
    "meta_title",
    "meta_keywords",
    "meta_description",
];

/// `$attributeTypeFields`: the value column of each attribute type.
const ATTRIBUTE_TYPE_FIELDS: [(&str, &str); 11] = [
    ("text", "text_value"),
    ("textarea", "text_value"),
    ("price", "float_value"),
    ("boolean", "boolean_value"),
    ("select", "integer_value"),
    ("multiselect", "text_value"),
    ("datetime", "datetime_value"),
    ("date", "date_value"),
    ("file", "text_value"),
    ("image", "text_value"),
    ("checkbox", "text_value"),
];

/// `seedAttributeValues($this->buildProductsDataByLocale())` with its `bulkInsert` captured: the
/// `product_attribute_values` rows the sample products get for a store that allows `locales` and
/// defaults to `default_locale`, built without writing them.
///
/// Non-translatable attributes (`status`, `price`, `sku`, ...) get one row per product whatever
/// the locales; translatable ones (`name`, `url_key`, ...) one row per product and allowed locale.
pub async fn attribute_value_rows(
    locales: &[String],
    default_locale: &str,
) -> laravel::Result<Vec<Map<String, Value>>> {
    let data = load_json_data().await?;

    let timestamp = laravel::now().format(DATETIME).to_string();

    let locale_products_data = build_products_data_by_locale(&data, &unique(locales), &timestamp);

    seed_attribute_values(&locale_products_data, default_locale).await
}

/// `run($parameters)`: the sample catalog's attributes, categories and home page sections, then
/// its products with their attribute values, channels and every relation.
pub async fn run(params: &InstallParameters) -> laravel::Result<()> {
    db::table("products").delete().await?;

    let seeder = ProductTableSeeder {
        data: load_json_data().await?,
        timestamp: laravel::now().format(DATETIME).to_string(),
        default_locale: params.default_locale.clone(),
        locales: unique(&params.allowed_locales),
    };

    seeder.seed_attribute_infrastructure().await?;

    category::sample_categories(params).await?;

    shop::sample_sections(params).await?;

    seeder.seed_products().await?;

    seeder.seed_product_relations().await?;

    sync_sequences(&SEQUENCED_TABLES).await
}

struct ProductTableSeeder {
    data: Value,
    timestamp: String,
    default_locale: String,
    locales: Vec<String>,
}

impl ProductTableSeeder {
    /// `seedProducts()`: the products in the default locale, their attribute values in every
    /// allowed locale, and the default channel for each.
    async fn seed_products(&self) -> laravel::Result<()> {
        let locale_products_data = build_products_data_by_locale(&self.data, &self.locales, &self.timestamp);

        let default_products = locale_products_data
            .iter()
            .find(|(locale, _)| *locale == self.default_locale)
            .map(|(_, products)| products.as_slice())
            .ok_or_else(|| laravel::Error::msg(format!("Undefined array key \"{}\"", self.default_locale)))?;

        let products = default_products
            .iter()
            .map(|row| {
                only(
                    row,
                    &[
                        "sku",
                        "type",
                        "created_at",
                        "updated_at",
                        "attribute_family_id",
                        "parent_id",
                    ],
                )
            })
            .collect();

        insert("products", products).await?;

        let rows = seed_attribute_values(&locale_products_data, &self.default_locale).await?;

        bulk_insert("product_attribute_values", rows).await?;

        self.seed_product_channels().await
    }

    /// `seedProductChannels()`: every product in the default channel.
    async fn seed_product_channels(&self) -> laravel::Result<()> {
        let ids: Vec<u32> = db::table("products").pluck("id").await?;

        let channels = ids
            .into_iter()
            .map(|id| row([("product_id", json!(id)), ("channel_id", json!(1))]))
            .collect();

        bulk_insert("product_channels", channels).await
    }

    /// `seedProductRelations()`.
    async fn seed_product_relations(&self) -> laravel::Result<()> {
        // seedConfigurableProducts(), seedGroupedProducts()
        self.insert_from_json("super_attributes", "product_super_attributes")
            .await?;
        self.insert_from_json("grouped_products", "product_grouped_products")
            .await?;

        self.seed_bundle_products().await?;
        self.seed_downloadable_products().await?;
        self.seed_booking_products().await?;

        // seedCategories(), seedCustomerGroupPrices(), seedInventories()
        bulk_insert("product_categories", self.rows("categories")).await?;
        self.insert_from_json_with_timestamps("customer_group_prices", "product_customer_group_prices")
            .await?;
        bulk_insert("product_inventories", self.rows("inventories")).await?;

        self.seed_images().await?;

        // seedProductLinks()
        self.insert_from_json("up_sells", "product_up_sells").await?;
        self.insert_from_json("cross_sells", "product_cross_sells").await?;
        self.insert_from_json("relations", "product_relations").await
    }

    /// `seedBundleProducts()`.
    async fn seed_bundle_products(&self) -> laravel::Result<()> {
        if self.items("bundle_options").is_empty() {
            return Ok(());
        }

        self.insert_stripping_translations("bundle_options", "product_bundle_options", false, None)
            .await?;

        self.insert_from_json("bundle_option_products", "product_bundle_option_products")
            .await?;

        self.insert_translations(
            "bundle_options",
            "product_bundle_option_translations",
            "product_bundle_option_id",
            &["label"],
        )
        .await
    }

    /// `seedDownloadableProducts()`: the links and samples, their files copied onto the private disk.
    async fn seed_downloadable_products(&self) -> laravel::Result<()> {
        if !self.items("downloadable_links").is_empty() {
            self.insert_stripping_translations(
                "downloadable_links",
                "product_downloadable_links",
                true,
                Some("downloadable-links"),
            )
            .await?;

            self.insert_translations(
                "downloadable_links",
                "product_downloadable_link_translations",
                "product_downloadable_link_id",
                &["title"],
            )
            .await?;
        }

        if !self.items("downloadable_samples").is_empty() {
            self.insert_stripping_translations(
                "downloadable_samples",
                "product_downloadable_samples",
                true,
                Some("downloadable-samples"),
            )
            .await?;

            self.insert_translations(
                "downloadable_samples",
                "product_downloadable_sample_translations",
                "product_downloadable_sample_id",
                &["title"],
            )
            .await?;
        }

        Ok(())
    }

    /// `seedBookingProducts()`.
    async fn seed_booking_products(&self) -> laravel::Result<()> {
        let items = self.items("booking_products");

        if items.is_empty() {
            return Ok(());
        }

        let booking_products = items
            .iter()
            .map(|item| {
                row([
                    ("id", item["id"].clone()),
                    ("product_id", item["product_id"].clone()),
                    ("type", item["type"].clone()),
                    ("qty", item["qty"].clone()),
                    ("location", item["location"].clone()),
                    ("show_location", item["show_location"].clone()),
                    ("available_every_week", item["available_every_week"].clone()),
                    ("available_from", parse_date_value(&item["available_from"])),
                    ("available_to", parse_date_value(&item["available_to"])),
                    ("created_at", json!(self.timestamp)),
                    ("updated_at", json!(self.timestamp)),
                ])
            })
            .collect();

        insert("booking_products", booking_products).await?;

        self.insert_from_json("booking_product_default_slots", "booking_product_default_slots")
            .await?;
        self.insert_from_json("booking_product_appointment_slots", "booking_product_appointment_slots")
            .await?;
        self.insert_from_json("booking_product_rental_slots", "booking_product_rental_slots")
            .await?;

        self.insert_from_json_with_timestamps("booking_product_table_slots", "booking_product_table_slots")
            .await?;

        if !self.items("booking_product_event_tickets").is_empty() {
            self.insert_stripping_translations(
                "booking_product_event_tickets",
                "booking_product_event_tickets",
                false,
                None,
            )
            .await?;

            self.insert_translations(
                "booking_product_event_tickets",
                "booking_product_event_ticket_translations",
                "booking_product_event_ticket_id",
                &["name", "description"],
            )
            .await?;
        }

        Ok(())
    }

    /// `seedImages()`: each image copied onto the public disk, skipping those not bundled.
    async fn seed_images(&self) -> laravel::Result<()> {
        let mut images = Vec::new();

        for item in self.items("images") {
            let directory = item["path"].as_str().unwrap_or_default();
            let file = item["file"].as_str().unwrap_or_default();

            let Some(path) = store_image(directory, &format!("products/{file}"), None).await? else {
                continue;
            };

            images.push(row([
                ("id", item["id"].clone()),
                ("type", item["type"].clone()),
                ("path", json!(path)),
                ("product_id", item["product_id"].clone()),
                ("position", item["position"].clone()),
            ]));
        }

        let ids: Vec<_> = images
            .iter()
            .filter_map(|row| row.get("id").and_then(Value::as_u64))
            .collect();
        bulk_insert("product_images", images).await?;
        for id in ids {
            crate::product::media_variants::enqueue(u32::try_from(id).map_err(|e| laravel::Error::msg(e.to_string()))?)
                .await?;
        }
        Ok(())
    }

    /// `seedAttributeInfrastructure()`: the attribute families, attributes, groups and options the
    /// sample products use, inserting only the rows that don't exist yet.
    async fn seed_attribute_infrastructure(&self) -> laravel::Result<()> {
        self.seed_missing_by_id("attribute_families", "attribute_families", "name", false)
            .await?;
        self.seed_missing_by_id("custom_attributes", "attributes", "admin_name", true)
            .await?;
        self.seed_attribute_translations().await?;
        self.seed_missing_by_id("attribute_groups", "attribute_groups", "name", false)
            .await?;
        self.seed_attribute_group_mappings().await?;
        self.seed_attribute_options().await
    }

    /// `seedAttributeFamilies()`, `seedCustomAttributes()`, `seedAttributeGroups()` and the options
    /// of `seedAttributeOptions()`: the rows whose id is missing, their `name_column` in the default
    /// locale.
    async fn seed_missing_by_id(
        &self,
        json_key: &str,
        table: &str,
        name_column: &str,
        with_timestamps: bool,
    ) -> laravel::Result<()> {
        let mut rows = Vec::new();

        for item in self.items(json_key) {
            if db::table(table)
                .filter(col("id").eq(sql_value(&item["id"])))
                .exists()
                .await?
            {
                continue;
            }

            let mut row = except_translations(&item);

            let name = translation(&item, &self.default_locale, name_column)
                .or_else(|| row.get(name_column).cloned())
                .unwrap_or_else(|| json!(""));
            row.insert(name_column.to_owned(), name);

            if with_timestamps {
                row.insert("created_at".to_owned(), json!(self.timestamp));
                row.insert("updated_at".to_owned(), json!(self.timestamp));
            }

            rows.push(row);
        }

        insert(table, rows).await
    }

    /// `seedAttributeTranslations()`: each custom attribute's name in the allowed locales it lacks.
    async fn seed_attribute_translations(&self) -> laravel::Result<()> {
        let items = self.items("custom_attribute_translations");

        if items.is_empty() {
            return Ok(());
        }

        let attribute_ids: Vec<i64> = items.iter().filter_map(|item| item["attribute_id"].as_i64()).collect();

        let existing: Vec<(u32, String)> = db::table("attribute_translations")
            .filter(col("attribute_id").is_in(&attribute_ids))
            .select(["attribute_id", "locale"])
            .get()
            .await?;

        let mut rows = Vec::new();

        for item in &items {
            for locale in &self.locales {
                let attribute_id = item["attribute_id"].as_i64().unwrap_or_default();

                if existing
                    .iter()
                    .any(|(id, code)| i64::from(*id) == attribute_id && code == locale)
                {
                    continue;
                }

                rows.push(row([
                    ("attribute_id", item["attribute_id"].clone()),
                    ("locale", json!(locale)),
                    ("name", translated(item, locale, "name")),
                ]));
            }
        }

        insert("attribute_translations", rows).await
    }

    /// `seedAttributeGroupMappings()`: the attribute-to-group mappings that don't exist yet.
    async fn seed_attribute_group_mappings(&self) -> laravel::Result<()> {
        let existing: Vec<(u32, u32)> = db::table("attribute_group_mappings")
            .select(["attribute_id", "attribute_group_id"])
            .get()
            .await?;

        let mappings = self
            .items("attribute_group_mappings")
            .into_iter()
            .filter(|mapping| {
                !existing.iter().any(|&(attribute_id, group_id)| {
                    Some(i64::from(attribute_id)) == mapping["attribute_id"].as_i64()
                        && Some(i64::from(group_id)) == mapping["attribute_group_id"].as_i64()
                })
            })
            .filter_map(|mapping| mapping.as_object().cloned())
            .collect();

        insert("attribute_group_mappings", mappings).await
    }

    /// `seedAttributeOptions()`: the missing options, then their labels in the allowed locales
    /// they lack.
    async fn seed_attribute_options(&self) -> laravel::Result<()> {
        if self.items("custom_attribute_options").is_empty() {
            return Ok(());
        }

        self.seed_missing_by_id("custom_attribute_options", "attribute_options", "admin_name", false)
            .await?;

        let translations = self.items("custom_attribute_option_translations");

        for locale in &self.locales {
            let mut rows = Vec::new();

            for item in &translations {
                let exists = db::table("attribute_option_translations")
                    .filter(col("attribute_option_id").eq(sql_value(&item["attribute_option_id"])))
                    .filter(col("locale").eq(locale.as_str()))
                    .exists()
                    .await?;

                if exists {
                    continue;
                }

                rows.push(row([
                    ("attribute_option_id", item["attribute_option_id"].clone()),
                    ("locale", json!(locale)),
                    ("label", translated(item, locale, "label")),
                ]));
            }

            insert("attribute_option_translations", rows).await?;
        }

        Ok(())
    }

    /// `insertFromJson($jsonKey, $table)`.
    async fn insert_from_json(&self, json_key: &str, table: &str) -> laravel::Result<()> {
        insert(table, self.rows(json_key)).await
    }

    /// `insertFromJsonWithTimestamps($jsonKey, $table)`.
    async fn insert_from_json_with_timestamps(&self, json_key: &str, table: &str) -> laravel::Result<()> {
        let rows = self
            .rows(json_key)
            .into_iter()
            .map(|mut item| {
                item.insert("created_at".to_owned(), json!(self.timestamp));
                item.insert("updated_at".to_owned(), json!(self.timestamp));
                item
            })
            .collect();

        insert(table, rows).await
    }

    /// `insertStrippingTranslations($jsonKey, $table, $withTimestamps, $transform)`, the only
    /// transform being `storeDownloadableFile($row, $directory)`.
    async fn insert_stripping_translations(
        &self,
        json_key: &str,
        table: &str,
        with_timestamps: bool,
        downloadable_directory: Option<&str>,
    ) -> laravel::Result<()> {
        let mut rows = Vec::new();

        for item in self.items(json_key) {
            let mut row = except_translations(&item);

            if let Some(directory) = downloadable_directory {
                row = store_downloadable_file(row, directory).await?;
            }

            if with_timestamps {
                row.insert("created_at".to_owned(), json!(self.timestamp));
                row.insert("updated_at".to_owned(), json!(self.timestamp));
            }

            rows.push(row);
        }

        insert(table, rows).await
    }

    /// `insertTranslations($items, $table, $foreignKey, $fieldMap)`: one row per item and allowed
    /// locale, each field from the locale's translation, else the English one, else empty.
    async fn insert_translations(
        &self,
        json_key: &str,
        table: &str,
        foreign_key: &str,
        fields: &[&str],
    ) -> laravel::Result<()> {
        let items = self.items(json_key);

        for locale in &self.locales {
            let rows = items
                .iter()
                .map(|item| {
                    let mut row = row([(foreign_key, item["id"].clone()), ("locale", json!(locale))]);

                    for field in fields {
                        row.insert((*field).to_owned(), translated(item, locale, field));
                    }

                    row
                })
                .collect();

            insert(table, rows).await?;
        }

        Ok(())
    }

    /// The items under `json_key` of the sample catalog.
    fn items(&self, json_key: &str) -> Vec<Value> {
        self.data[json_key].as_array().cloned().unwrap_or_default()
    }

    /// The items under `json_key` of the sample catalog, as rows to insert.
    fn rows(&self, json_key: &str) -> Vec<Map<String, Value>> {
        self.items(json_key)
            .into_iter()
            .filter_map(|item| item.as_object().cloned())
            .collect()
    }
}

/// `storeDownloadableFile($row, $directory)`: the row's `source_file` copied onto the private disk
/// under `products/{product_id}/{directory}`, its path stored as `file`.
async fn store_downloadable_file(mut row: Map<String, Value>, directory: &str) -> laravel::Result<Map<String, Value>> {
    let source = row.remove("source_file");

    let file = match source
        .as_ref()
        .and_then(Value::as_str)
        .filter(|source| !source.is_empty())
    {
        Some(source) => {
            let product_id = row.get("product_id").map(php_string).unwrap_or_default();

            store_private_file(&format!("products/{product_id}/{directory}"), source).await?
        }
        None => None,
    };

    row.insert("file".to_owned(), json!(file));

    Ok(row)
}

/// `storePrivateFile($targetPath, $file)`: a bundled downloadable copied onto the private disk
/// under a random name, or `None` when it isn't bundled.
async fn store_private_file(directory: &str, file: &str) -> laravel::Result<Option<String>> {
    let source = super::data_path("downloadables").join(file);

    if !source.is_file() {
        return Ok(None);
    }

    let extension = source
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    let path = format!("{directory}/{}.{extension}", str::random(40));

    disk("private")?.put(&path, tokio::fs::read(&source).await?).await?;

    Ok(Some(path))
}

/// `DB::table($table)->insert($rows)`: the rows in one statement, with the first row's columns.
async fn insert(table: &str, rows: Vec<Map<String, Value>>) -> laravel::Result<()> {
    let Some(first) = rows.first() else {
        return Ok(());
    };

    let columns: Vec<String> = first.keys().cloned().collect();

    let values: Vec<Values> = rows
        .iter()
        .map(|row| {
            columns.iter().fold(Values::new(), |values, column| {
                values.set(column, sql_value(row.get(column).unwrap_or(&Value::Null)))
            })
        })
        .collect();

    db::table(table).insert(values).await?;

    Ok(())
}

/// `bulkInsert($table, $rows)`: the rows in chunks of `CHUNK_SIZE`.
async fn bulk_insert(table: &str, rows: Vec<Map<String, Value>>) -> laravel::Result<()> {
    for chunk in rows.chunks(CHUNK_SIZE) {
        insert(table, chunk.to_vec()).await?;
    }

    Ok(())
}

fn row<const N: usize>(columns: [(&str, Value); N]) -> Map<String, Value> {
    columns
        .into_iter()
        .map(|(column, value)| (column.to_owned(), value))
        .collect()
}

/// `Arr::only($row, $keys)`.
fn only(source: &Map<String, Value>, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| source.get(*key).map(|value| ((*key).to_owned(), value.clone())))
        .collect()
}

/// `Arr::except($item, ['translations'])`.
fn except_translations(item: &Value) -> Map<String, Value> {
    let mut row = item.as_object().cloned().unwrap_or_default();
    row.remove("translations");
    row
}

/// `data_get($item, "translations.$locale.$field")`.
fn translation(item: &Value, locale: &str, field: &str) -> Option<Value> {
    item.get("translations")?.get(locale)?.get(field).cloned()
}

/// `data_get($item, "translations.$locale.$field", data_get($item, "translations.en.$field", ''))`.
fn translated(item: &Value, locale: &str, field: &str) -> Value {
    translation(item, locale, field)
        .or_else(|| translation(item, "en", field))
        .unwrap_or_else(|| json!(""))
}

/// A JSON scalar as PHP casts it to a string.
fn php_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// `array_values(array_unique($locales))`.
fn unique(locales: &[String]) -> Vec<String> {
    let mut unique: Vec<String> = Vec::new();

    for locale in locales {
        if !unique.contains(locale) {
            unique.push(locale.clone());
        }
    }

    unique
}

/// `buildProductsDataByLocale()`: every sample product's attribute data in each locale.
fn build_products_data_by_locale(
    data: &Value,
    locales: &[String],
    timestamp: &str,
) -> Vec<(String, Vec<Map<String, Value>>)> {
    let products = data["products"].as_array().cloned().unwrap_or_default();

    locales
        .iter()
        .map(|locale| {
            let products = products
                .iter()
                .map(|product| build_single_product_data(product, locale, timestamp))
                .collect();

            (locale.clone(), products)
        })
        .collect()
}

/// `seedAttributeValues($localeProductsData)`: one row per product, attribute and (for an
/// attribute valued per locale) locale; only the default locale's data seeds the attributes that
/// are not locale specific.
async fn seed_attribute_values(
    locale_products_data: &[(String, Vec<Map<String, Value>>)],
    default_locale: &str,
) -> laravel::Result<Vec<Map<String, Value>>> {
    let attributes = Attribute::query().get().await?;

    let mut null_columns = Map::new();
    for (_, field) in ATTRIBUTE_TYPE_FIELDS {
        null_columns.insert(field.to_owned(), Value::Null);
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut rows = Vec::new();

    for (locale, products_data) in locale_products_data {
        for product_data in products_data {
            for (code, value) in product_data {
                if SKIP_ATTRIBUTES.contains(&code.as_str()) {
                    continue;
                }

                if locale != default_locale && !LOCALE_SPECIFIC_ATTRIBUTES.contains(&code.as_str()) {
                    continue;
                }

                let Some(attribute) = attributes.iter().find(|attribute| attribute.code == *code) else {
                    continue;
                };

                let product_id = &product_data["product_id"];

                let unique_id = [
                    attribute.value_per_channel.then(|| "default".to_owned()),
                    attribute.value_per_locale.then(|| locale.clone()),
                    php_filled(product_id),
                    Some(attribute.id.to_string()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("|");

                if !seen.insert(unique_id.clone()) {
                    continue;
                }

                let mut row = null_columns.clone();
                row.insert("attribute_id".to_owned(), json!(attribute.id));
                row.insert("product_id".to_owned(), product_id.clone());
                row.insert(
                    "channel".to_owned(),
                    if attribute.value_per_channel {
                        json!("default")
                    } else {
                        Value::Null
                    },
                );
                row.insert(
                    "locale".to_owned(),
                    if attribute.value_per_locale {
                        json!(locale)
                    } else {
                        Value::Null
                    },
                );
                row.insert("unique_id".to_owned(), json!(unique_id));
                row.insert("json_value".to_owned(), Value::Null);

                if let Some((_, field)) = ATTRIBUTE_TYPE_FIELDS
                    .iter()
                    .find(|(attribute_type, _)| *attribute_type == attribute.r#type)
                {
                    row.insert((*field).to_owned(), value.clone());
                }

                rows.push(row);
            }
        }
    }

    Ok(rows)
}

/// `buildSingleProductData($product, $locale)`: a product's attribute data in a locale, its texts
/// from the locale's translation or else the English one.
fn build_single_product_data(product: &Value, locale: &str, timestamp: &str) -> Map<String, Value> {
    let translations = product["translations"]
        .get(locale)
        .or_else(|| product["translations"].get("en"))
        .cloned()
        .unwrap_or_else(|| json!({}));

    let translated = |key: &str| translations.get(key).cloned().unwrap_or_else(|| json!(""));

    let mut result = Map::new();

    let mut put = |key: &str, value: Value| {
        result.insert(key.to_owned(), value);
    };

    put("sku", product["sku"].clone());
    put("type", product["type"].clone());
    put("product_number", product["product_number"].clone());
    put("name", translated("name"));
    put("short_description", translated("short_description"));
    put("description", translated("description"));
    put("url_key", product["url_key"].clone());
    put("new", product["new"].clone());
    put("featured", product["featured"].clone());
    put("status", product["status"].clone());
    put("meta_title", translated("meta_title"));
    put("meta_keywords", translated("meta_keywords"));
    put("meta_description", translated("meta_description"));
    put("price", product["price"].clone());
    put("special_price", product["special_price"].clone());
    put("special_price_from", parse_date_value(&product["special_price_from"]));
    put("special_price_to", parse_date_value(&product["special_price_to"]));
    put("weight", product["weight"].clone());
    put("created_at", json!(timestamp));
    put("updated_at", json!(timestamp));
    put("locale", json!(locale));
    put("channel", json!("default"));
    put("attribute_family_id", product["attribute_family_id"].clone());
    put("product_id", product["product_id"].clone());
    put("parent_id", product["parent_id"].clone());
    put("visible_individually", product["visible_individually"].clone());

    if let Some(product) = product.as_object() {
        for code in SELECT_ATTRIBUTE_CODES {
            if let Some(value) = product.get(code) {
                result.insert(code.to_owned(), value.clone());
            }
        }
    }

    result
}

/// `parseDateValue($value)`: `now`, `tomorrow` and `+N days` as datetimes, any other value as it
/// is, and a blank one as `null`.
fn parse_date_value(value: &Value) -> Value {
    let Some(text) = value.as_str().filter(|text| !text.trim().is_empty()) else {
        return Value::Null;
    };

    // `Carbon::now()`: the wall-clock time in the application timezone, as Bagisto stores it.
    let now = crate::support::php::now();

    match text {
        "now" => json!(now.format(DATETIME)),
        "tomorrow" => json!((now.start_of_day().unwrap_or_else(|_| now.clone()) + 1.day()).format(DATETIME)),
        _ if text.starts_with('+') && text.contains("day") => {
            let days: i64 = text[1..].split(' ').next().unwrap_or_default().parse().unwrap_or(0);

            json!((now + days.days()).format(DATETIME))
        }
        _ => json!(text),
    }
}

/// A value `collect()->filter()` keeps, as text: not null, `0`, `"0"` or `""`.
fn php_filled(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::Number(number) if number.as_f64() == Some(0.0) => None,
        Value::String(text) if text.is_empty() || text == "0" => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

/// `loadJsonData()`: the sample catalog the installer ships.
async fn load_json_data() -> laravel::Result<Value> {
    let path = super::data_path("demo-products.json");

    // The crates.io package leaves the demo catalogue out to stay under the registry's size cap.
    if !path.is_file() {
        return Err(laravel::Error::msg(format!(
            "the demo catalogue isn't installed at {}: install rusty-register from its git repository \
             or a local checkout to seed the sample products",
            path.display()
        )));
    }

    Ok(serde_json::from_slice(&tokio::fs::read(path).await?)?)
}
