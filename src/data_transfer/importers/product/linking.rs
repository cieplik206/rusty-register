//! `linkBatch()`: the batch's products linked to the products they name, as configurable
//! variants, grouped products, bundle options, booking settings and related products.

use std::collections::BTreeMap;

use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

use super::importing::ATTRIBUTE_TYPE_COLUMNS;
use super::php::{self, parse_options};
use super::{
    Base, PRODUCT_TYPE_BOOKING, PRODUCT_TYPE_BUNDLE, PRODUCT_TYPE_CONFIGURABLE, PRODUCT_TYPE_GROUPED, Products, Row,
    batch_rows, entry, loosely_equal, null_offset, null_property, pairs, pluck_text, update_batch, upsert,
};
use crate::data_transfer::import::STATE_LINKED;
use crate::data_transfer::source::php_string;
use crate::models::data_transfer::ImportBatch;
use crate::product::booking;
use crate::support::core;
use crate::support::core::repositories::{RepositoryEntityCreated, fill};
use crate::support::translator;

const PRODUCT_BUNDLE_OPTION_REPOSITORY: &str = "Webkul\\Product\\Repositories\\ProductBundleOptionRepository";

/// `$configurableVariants`: by parent SKU, each variant's super attribute options by its SKU.
type ConfigurableVariants = Vec<(String, Vec<(String, Map<String, Value>)>)>;

/// `$groupAssociations`: by grouped product SKU, each associated SKU's quantity.
type GroupAssociations = Vec<(String, Vec<(String, String)>)>;

/// `$bundleOptions`: by bundle SKU and locale, the options by name.
type BundleOptions = Vec<(String, Vec<(String, Vec<(String, BundleOption)>)>)>;

/// `$links`: by table, the linked SKUs of each SKU.
type Links = Vec<(String, Vec<(String, Vec<String>)>)>;

/// An option of a bundle: its `attributes` and the products it offers (`skus`).
#[derive(Default)]
struct BundleOption {
    attributes: Row,
    skus: Vec<(String, Row)>,
}

/// An entry of `$bookingData`.
struct BookingEntry {
    r#type: String,
    qty: i64,
    location: Value,
    show_location: i64,
    available_every_week: i64,
    available_from: Value,
    available_to: Value,
    allow_cancellation: i64,
    type_config: Map<String, Value>,
    slots_raw: Vec<Map<String, Value>>,
    tickets_raw: Vec<Map<String, Value>>,
}

/// A bundle option that exists, with one of its labels (`getExistingBundleOptions()`).
#[derive(db::FromRow)]
struct ExistingBundleOption {
    id: u32,
    label: Option<String>,
    product_id: u32,
}

/// An attribute option a variant's super attribute may name.
#[derive(db::FromRow)]
struct SuperAttributeOption {
    id: u32,
    attribute_id: u32,
    admin_name: Option<String>,
}

impl Products {
    /// `linkBatch($batch)`.
    pub async fn link_batch(&mut self, _base: &mut Base, batch: &ImportBatch) -> laravel::Result<()> {
        let rows = batch_rows(batch);

        self.sku_storage.load(&pluck_text(&rows, "sku")).await?;

        let mut configurable_variants = ConfigurableVariants::new();
        let mut group_associations = GroupAssociations::new();
        let mut bundle_options = BundleOptions::new();
        let mut booking_data: Vec<(String, BookingEntry)> = Vec::new();
        let mut links = Links::new();

        for row in &rows {
            prepare_configurable_variants(row, &mut configurable_variants)?;
            prepare_group_associations(row, &mut group_associations)?;
            prepare_bundle_options(row, &mut bundle_options)?;
            prepare_booking_data(row, &mut booking_data)?;
            prepare_links(row, &mut links)?;
        }

        self.save_configurable_variants(&configurable_variants).await?;
        self.save_group_associations(&group_associations).await?;
        self.save_bundle_options(&bundle_options).await?;
        self.save_booking_data(&booking_data).await?;
        self.save_links(&links).await?;

        update_batch(batch, STATE_LINKED, None).await
    }

    /// `saveConfigurableVariants($configurableVariants)`: the variants moved under their parent,
    /// with the parent's super attributes and each variant's option of them.
    async fn save_configurable_variants(
        &mut self,
        configurable_variants: &ConfigurableVariants,
    ) -> laravel::Result<()> {
        if configurable_variants.is_empty() {
            return Ok(());
        }

        let variant_skus = unique(
            configurable_variants
                .iter()
                .flat_map(|(_, variants)| variants.iter().map(|(sku, _)| sku.clone())),
        );

        self.load_unloaded_skus(&variant_skus).await?;

        let options = self.super_attribute_options(configurable_variants).await?;

        let mut parent_associations = Vec::new();
        let mut super_attributes = Vec::new();
        let mut super_attribute_values = Vec::new();

        for (sku, variants) in configurable_variants {
            let product = self.sku_storage.get(sku);

            for (variant_sku, variant_super_attributes) in variants {
                let variant = self.sku_storage.get(variant_sku);
                let product = product.ok_or_else(null_offset)?;

                parent_associations.push(pairs(&[
                    ("sku", json!(variant_sku)),
                    ("parent_id", json!(product.id)),
                    (
                        "type",
                        json!(variant.map_or("simple", |variant| variant.r#type.as_str())),
                    ),
                    (
                        "attribute_family_id",
                        json!(variant.map_or(product.attribute_family_id, |variant| variant.attribute_family_id)),
                    ),
                ]));

                for (super_attribute_code, option_label) in variant_super_attributes {
                    let attribute = self
                        .attribute(super_attribute_code)
                        .ok_or_else(|| null_property("id"))?;

                    let option = options
                        .iter()
                        .find(|option| {
                            option.attribute_id == attribute.id
                                && loosely_equal(
                                    &option.admin_name.clone().map_or(Value::Null, Value::String),
                                    option_label,
                                )
                        })
                        .ok_or_else(|| null_property("id"))?;

                    let variant = variant.ok_or_else(null_offset)?;

                    let mut value: Row = ATTRIBUTE_TYPE_COLUMNS
                        .iter()
                        .map(|column| ((*column).to_owned(), Value::Null))
                        .collect();

                    value.insert("product_id".to_owned(), json!(variant.id));
                    value.insert("attribute_id".to_owned(), json!(attribute.id));
                    value.insert(attribute.column_name().to_owned(), json!(option.id));
                    value.insert("channel".to_owned(), Value::Null);
                    value.insert("locale".to_owned(), Value::Null);

                    let unique_id =
                        php::filter_join(&[Value::Null, Value::Null, json!(variant.id), json!(attribute.id)]);

                    value.insert("unique_id".to_owned(), json!(unique_id));

                    super_attribute_values.push(value);
                }
            }

            if let Some((_, first_variant)) = variants.first() {
                for attribute_code in first_variant.keys() {
                    let attribute = self.attribute(attribute_code).ok_or_else(|| null_property("id"))?;
                    let product = product.ok_or_else(null_offset)?;

                    super_attributes.push(pairs(&[
                        ("product_id", json!(product.id)),
                        ("attribute_id", json!(attribute.id)),
                    ]));
                }
            }
        }

        upsert("products", &parent_associations, &["sku"], true).await?;

        upsert(
            "product_super_attributes",
            &super_attributes,
            &["product_id", "attribute_id"],
            false,
        )
        .await?;

        upsert(
            "product_attribute_values",
            &super_attribute_values,
            &["unique_id"],
            false,
        )
        .await
    }

    /// `getSuperAttributeOptions($variants)`: the attribute options named by any variant.
    async fn super_attribute_options(
        &self,
        configurable_variants: &ConfigurableVariants,
    ) -> laravel::Result<Vec<SuperAttributeOption>> {
        let mut labels = Vec::new();

        for (_, variants) in configurable_variants {
            for (_, attributes) in variants {
                for value in attributes.values() {
                    flatten(value, &mut labels);
                }
            }
        }

        let labels = unique(labels.into_iter());

        db::table("attribute_options")
            .select(["id", "attribute_id", "admin_name"])
            .filter(col("admin_name").is_in(&labels))
            .get::<SuperAttributeOption>()
            .await
    }

    /// `saveGroupAssociations($groupAssociations)`: each grouped product's products in order.
    async fn save_group_associations(&mut self, group_associations: &GroupAssociations) -> laravel::Result<()> {
        if group_associations.is_empty() {
            return Ok(());
        }

        let associated_skus = unique(
            group_associations
                .iter()
                .flat_map(|(_, associated)| associated.iter().map(|(sku, _)| sku.clone())),
        );

        self.load_unloaded_skus(&associated_skus).await?;

        let mut rows = Vec::new();

        for (sku, associated) in group_associations {
            let product = self.sku_storage.get(sku);
            let mut sort_order = 0;

            for (associated_sku, qty) in associated {
                let Some(associated_product) = self.sku_storage.get(associated_sku) else {
                    continue;
                };

                let product = product.ok_or_else(null_offset)?;

                rows.push(pairs(&[
                    ("qty", json!(qty)),
                    ("sort_order", json!(sort_order)),
                    ("product_id", json!(product.id)),
                    ("associated_product_id", json!(associated_product.id)),
                ]));

                sort_order += 1;
            }
        }

        upsert(
            "product_grouped_products",
            &rows,
            &["product_id", "associated_product_id"],
            false,
        )
        .await
    }

    /// `saveBundleOptions($bundleOptions)`: each bundle's options created or updated, with their
    /// label in every locale and their products.
    async fn save_bundle_options(&mut self, bundle_options: &BundleOptions) -> laravel::Result<()> {
        if bundle_options.is_empty() {
            return Ok(());
        }

        let associated_skus = unique(bundle_options.iter().flat_map(|(_, locales)| {
            locales.iter().flat_map(|(_, options)| {
                options
                    .iter()
                    .flat_map(|(_, option)| option.skus.iter().map(|(sku, _)| sku.clone()))
            })
        }));

        self.load_unloaded_skus(&associated_skus).await?;

        let existing_options = self.existing_bundle_options(bundle_options).await?;

        let mut options_data = Vec::new();
        let mut products_data = Vec::new();
        let mut translations_data = Vec::new();

        for (sku, locale_options) in bundle_options {
            let product = self.stored(sku)?;
            let mut option_ids = Vec::new();

            for (option_name, option) in locale_options
                .first()
                .map(|(_, options)| options.as_slice())
                .unwrap_or_default()
            {
                let existing = existing_options.iter().find(|existing| {
                    existing.product_id == product.id
                        && loosely_equal(
                            &existing.label.clone().map_or(Value::Null, Value::String),
                            &json!(option_name),
                        )
                });

                let option_id = match existing {
                    None => {
                        let values = ["type", "is_required", "sort_order"].iter().fold(
                            Values::new().set("product_id", product.id),
                            |values, column| {
                                fill::set(values, column, option.attributes.get(*column).unwrap_or(&Value::Null))
                            },
                        );

                        let id = db::table("product_bundle_options").insert_get_id(values, "id").await?;
                        let id = u32::try_from(id).unwrap_or_default();

                        RepositoryEntityCreated {
                            repository: PRODUCT_BUNDLE_OPTION_REPOSITORY,
                            id: u64::from(id),
                        }
                        .dispatch()
                        .await?;

                        id
                    }
                    Some(existing) => {
                        let mut row = pairs(&[("id", json!(existing.id)), ("product_id", json!(product.id))]);

                        for column in ["type", "is_required", "sort_order"] {
                            row.insert(
                                column.to_owned(),
                                option.attributes.get(column).cloned().unwrap_or(Value::Null),
                            );
                        }

                        options_data.push(row);

                        existing.id
                    }
                };

                option_ids.push(option_id);

                for (associated_sku, option_product) in &option.skus {
                    let associated_product = self.stored(associated_sku)?;

                    products_data.push(pairs(&[
                        ("product_bundle_option_id", json!(option_id)),
                        ("product_id", json!(associated_product.id)),
                        ("qty", option_product["qty"].clone()),
                        ("is_default", option_product["is_default"].clone()),
                        ("sort_order", option_product["sort_order"].clone()),
                    ]));
                }
            }

            for (locale, options) in locale_options {
                for (key, (option_name, _)) in options.iter().enumerate() {
                    let Some(option_id) = option_ids.get(key) else {
                        continue;
                    };

                    translations_data.push(pairs(&[
                        ("product_bundle_option_id", json!(option_id)),
                        ("label", json!(option_name)),
                        ("locale", json!(locale)),
                    ]));
                }
            }
        }

        if !options_data.is_empty() {
            upsert("product_bundle_options", &options_data, &["id"], false).await?;
        }

        if !products_data.is_empty() {
            upsert(
                "product_bundle_option_translations",
                &translations_data,
                &["product_bundle_option_id", "label", "locale"],
                false,
            )
            .await?;

            upsert(
                "product_bundle_option_products",
                &products_data,
                &["product_id", "product_bundle_option_id"],
                false,
            )
            .await?;
        }

        Ok(())
    }

    /// `getExistingBundleOptions($bundleOptions)`: the bundles' options with a label the file
    /// names in its locale.
    async fn existing_bundle_options(
        &self,
        bundle_options: &BundleOptions,
    ) -> laravel::Result<Vec<ExistingBundleOption>> {
        let mut conditions = Vec::new();

        for (sku, locale_options) in bundle_options {
            let product = self.sku_storage.get(sku);

            for (locale, options) in locale_options {
                for (option_name, _) in options {
                    let product = product.ok_or_else(null_offset)?;

                    conditions.push(
                        col("product_bundle_options.product_id").eq(product.id)
                            & col("product_bundle_option_translations.label").eq(option_name.as_str())
                            & col("product_bundle_option_translations.locale").eq(locale.as_str()),
                    );
                }
            }
        }

        let mut query = db::table("product_bundle_options")
            .select([
                "product_bundle_options.id",
                "product_bundle_option_translations.label",
                "product_bundle_options.product_id",
            ])
            .left_join(
                "product_bundle_option_translations",
                col("product_bundle_option_translations.product_bundle_option_id").eq(col("product_bundle_options.id")),
            );

        if let Some(condition) = conditions.into_iter().reduce(|all, condition| all | condition) {
            query = query.filter(condition);
        }

        query.get::<ExistingBundleOption>().await
    }

    /// `saveBookingData($bookingData)`: each booking product's settings created or updated with
    /// the slots or tickets of its type.
    async fn save_booking_data(&self, booking_data: &[(String, BookingEntry)]) -> laravel::Result<()> {
        if booking_data.is_empty() {
            return Ok(());
        }

        for (sku, entry) in booking_data {
            let Some(product) = self.sku_storage.get(sku) else {
                continue;
            };

            let mut data = json!({
                "type": entry.r#type,
                "qty": entry.qty,
                "location": entry.location,
                "show_location": entry.show_location,
                "available_every_week": entry.available_every_week,
                "available_from": entry.available_from,
                "available_to": entry.available_to,
                "allow_cancellation": entry.allow_cancellation,
                "product_id": product.id,
            });

            merge_booking_type_data(&mut data, entry).await?;

            let existing: Option<u64> = db::table("booking_products")
                .filter(col("product_id").eq(product.id))
                .value("id")
                .await?;

            match existing {
                Some(id) => booking::update(data, id).await?,
                None => booking::create(data).await?,
            }
        }

        Ok(())
    }

    /// `saveLinks($links)`: the related, cross-sell and up-sell products that exist.
    async fn save_links(&mut self, links: &Links) -> laravel::Result<()> {
        let linked_skus = unique(
            links
                .iter()
                .flat_map(|(_, table_links)| table_links.iter().flat_map(|(_, skus)| skus.iter().cloned())),
        );

        self.load_unloaded_skus(&linked_skus).await?;

        for (table, table_links) in links {
            let mut rows = Vec::new();

            for (sku, linked_skus) in table_links {
                let product = self.sku_storage.get(sku);

                for linked_sku in linked_skus {
                    let Some(linked_product) = self.sku_storage.get(linked_sku) else {
                        continue;
                    };

                    let product = product.ok_or_else(null_offset)?;

                    rows.push(pairs(&[
                        ("parent_id", json!(product.id)),
                        ("child_id", json!(linked_product.id)),
                    ]));
                }
            }

            upsert(table, &rows, &["parent_id", "child_id"], false).await?;
        }

        Ok(())
    }
}

/// `prepareConfigurableVariants($rowData, $configurableVariants)`: `sku=..,attribute=option`
/// variants separated by `|`.
fn prepare_configurable_variants(row: &Row, configurable_variants: &mut ConfigurableVariants) -> laravel::Result<()> {
    if php::text(row, "type")? != PRODUCT_TYPE_CONFIGURABLE && php::is_empty(row, "configurable_variants") {
        return Ok(());
    }

    let sku = php::text(row, "sku")?;

    for variant in php::text(row, "configurable_variants")?.split('|') {
        let mut attributes = parse_options(variant);
        let variant_sku = php_string(attributes.get("sku").ok_or_else(|| php::undefined_key("sku"))?);

        attributes.shift_remove("sku");

        *entry(entry(configurable_variants, &sku), &variant_sku) = attributes;
    }

    Ok(())
}

/// `prepareGroupAssociations($rowData, $groupAssociations)`: `sku=qty` pairs.
fn prepare_group_associations(row: &Row, group_associations: &mut GroupAssociations) -> laravel::Result<()> {
    if php::text(row, "type")? != PRODUCT_TYPE_GROUPED && php::is_empty(row, "associated_skus") {
        return Ok(());
    }

    let sku = php::text(row, "sku")?;

    for associated in php::text(row, "associated_skus")?.split(',') {
        let mut parts = associated.split('=');
        let associated_sku = parts.next().unwrap_or_default();
        let qty = parts.next().ok_or_else(|| php::undefined_key("1"))?;

        *entry(entry(group_associations, &sku), associated_sku) = qty.to_owned();
    }

    Ok(())
}

/// `prepareBundleOptions($rowData, $bundleOptions)`: `name=..,type=..,required=..,sku=..,
/// qty=..,default=..` products separated by `|`, grouped into options by name.
fn prepare_bundle_options(row: &Row, bundle_options: &mut BundleOptions) -> laravel::Result<()> {
    if php::text(row, "type")? != PRODUCT_TYPE_BUNDLE && php::is_empty(row, "bundle_options") {
        return Ok(());
    }

    let sku = php::text(row, "sku")?;
    let locale = php::text(row, "locale")?;

    let mut option_sort_order = 0;
    let mut product_sort_order: Option<i64> = None;

    for option in php::text(row, "bundle_options")?.split('|') {
        let attributes = parse_options(option);
        let value = |key: &str| attributes.get(key).cloned().ok_or_else(|| php::undefined_key(key));

        let name = php_string(&value("name")?);
        let locale_options = entry(entry(bundle_options, &sku), &locale);

        if !locale_options.iter().any(|(existing, _)| *existing == name) {
            product_sort_order = Some(0);

            let option = entry(locale_options, &name);

            option.attributes = pairs(&[
                ("type", value("type")?),
                ("is_required", value("required")?),
                ("sort_order", json!(option_sort_order)),
            ]);

            option_sort_order += 1;
        }

        let option_sku = php_string(&value("sku")?);
        let qty = value("qty")?;
        let is_default = value("default")?;

        let sort_order =
            product_sort_order.ok_or_else(|| laravel::Error::msg("Undefined variable $productSortOrder"))?;
        product_sort_order = Some(sort_order + 1);

        *entry(&mut entry(locale_options, &name).skus, &option_sku) = pairs(&[
            ("qty", qty),
            ("is_default", is_default),
            ("sort_order", json!(sort_order)),
        ]);
    }

    Ok(())
}

/// `prepareBookingData($rowData, $bookingData)`: the booking's settings, then its type's
/// settings, then its slots or tickets, separated by `|`.
fn prepare_booking_data(row: &Row, booking_data: &mut Vec<(String, BookingEntry)>) -> laravel::Result<()> {
    if row.get("type").map(php_string).as_deref() != Some(PRODUCT_TYPE_BOOKING) || php::is_empty(row, "booking_options")
    {
        return Ok(());
    }

    let text = php::text(row, "booking_options")?;
    let mut sections = text.split('|');

    let config = parse_options(sections.next().unwrap_or_default());

    if php::empty(config.get("type")) {
        return Ok(());
    }

    let booking_type = php_string(&config["type"]);
    let force_date_range = matches!(booking_type.as_str(), "default" | "event");
    let flag = |key: &str| i64::from(!php::empty(config.get(key)));
    let value = |key: &str| config.get(key).cloned().unwrap_or(Value::Null);

    let mut entry = BookingEntry {
        r#type: booking_type.clone(),
        qty: config.get("qty").map_or(0, php::int),
        location: value("location"),
        show_location: flag("show_location"),
        available_every_week: if force_date_range {
            0
        } else {
            flag("available_every_week")
        },
        available_from: value("available_from"),
        available_to: value("available_to"),
        allow_cancellation: if config.contains_key("allow_cancellation") {
            flag("allow_cancellation")
        } else {
            1
        },
        type_config: Map::new(),
        slots_raw: Vec::new(),
        tickets_raw: Vec::new(),
    };

    let mut sections = sections.peekable();

    if entry.r#type != "event"
        && let Some(section) = sections.next()
    {
        entry.type_config = parse_options(section);
    }

    for section in sections {
        let record = parse_options(section);

        if record.is_empty() {
            continue;
        }

        if entry.r#type == "event" && php::isset(&record, "ticket") {
            entry.tickets_raw.push(record);
        } else {
            entry.slots_raw.push(record);
        }
    }

    let sku = php::text(row, "sku")?;

    match booking_data.iter_mut().find(|(existing, _)| *existing == sku) {
        Some((_, existing)) => *existing = entry,
        None => booking_data.push((sku, entry)),
    }

    Ok(())
}

/// `prepareLinks($rowData, $links)`: the related, cross-sell and up-sell SKUs.
fn prepare_links(row: &Row, links: &mut Links) -> laravel::Result<()> {
    let link_table_mapping = [
        ("related", "product_relations"),
        ("cross_sell", "product_cross_sells"),
        ("up_sell", "product_up_sells"),
    ];

    for (link_type, table) in link_table_mapping {
        let column = format!("{link_type}_skus");

        if php::is_empty(row, &column) {
            continue;
        }

        let linked_skus = entry(entry(links, table), &php::text(row, "sku")?);

        *linked_skus = php::text_or_empty(row, &column).split(',').map(str::to_owned).collect();
    }

    Ok(())
}

/// `mergeBookingTypeData($data, $entry)`: the settings and slots of the booking's type.
async fn merge_booking_type_data(data: &mut Value, entry: &BookingEntry) -> laravel::Result<()> {
    let config = &entry.type_config;
    let int = |key: &str| config.get(key).map_or(0, php::int);
    let float = |key: &str| config.get(key).map_or(0.0, php::float);
    let text = |key: &str, default: &str| config.get(key).cloned().unwrap_or_else(|| json!(default));
    let same_slot_all_days = i64::from(!php::empty(config.get("same_slot_all_days")));

    match entry.r#type.as_str() {
        "default" => {
            let booking_type = text("booking_type", "many");

            data["slots"] = build_slots_matrix(&entry.slots_raw, booking_type == json!("one"), false);
            data["booking_type"] = booking_type;
            data["duration"] = json!(int("duration"));
            data["break_time"] = json!(int("break_time"));
        }
        "appointment" => {
            data["duration"] = json!(int("duration"));
            data["break_time"] = json!(int("break_time"));
            data["same_slot_all_days"] = json!(same_slot_all_days);
            data["slots"] = build_slots_matrix(&entry.slots_raw, false, same_slot_all_days != 0);
        }
        "table" => {
            data["price_type"] = text("price_type", "guest");
            data["guest_limit"] = json!(int("guest_limit"));
            data["duration"] = json!(int("duration"));
            data["break_time"] = json!(int("break_time"));
            data["prevent_scheduling_before"] = json!(int("prevent_scheduling_before"));
            data["same_slot_all_days"] = json!(same_slot_all_days);
            data["slots"] = build_slots_matrix(&entry.slots_raw, false, same_slot_all_days != 0);
        }
        "rental" => {
            data["renting_type"] = text("renting_type", "daily");
            data["daily_price"] = json!(float("daily_price"));
            data["hourly_price"] = json!(float("hourly_price"));
            data["same_slot_all_days"] = json!(same_slot_all_days);
            data["slots"] = build_slots_matrix(&entry.slots_raw, false, same_slot_all_days != 0);
        }
        "event" => {
            data["tickets"] = build_tickets(&entry.tickets_raw).await?;
        }
        _ => {}
    }

    Ok(())
}

/// `buildSlotsMatrix($slotsRaw, $isOneForMany, $sameSlotAllDays)`: the slots as the booking
/// form posts them, per week for one booking of many days, for every day alike, or by day.
fn build_slots_matrix(slots_raw: &[Map<String, Value>], one_for_many: bool, same_slot_all_days: bool) -> Value {
    let field = |raw: &Map<String, Value>, key: &str| raw.get(key).cloned().unwrap_or(Value::Null);

    if one_for_many {
        let slots: Vec<Value> = slots_raw
            .iter()
            .enumerate()
            .filter(|(_, raw)| {
                ["from_day", "to_day", "from", "to"]
                    .iter()
                    .all(|key| php::isset(raw, key))
            })
            .map(|(index, raw)| {
                json!({
                    "id": index,
                    "from_day": php::int(&raw["from_day"]),
                    "from": field(raw, "from"),
                    "to_day": php::int(&raw["to_day"]),
                    "to": field(raw, "to"),
                })
            })
            .collect();

        return Value::Array(slots);
    }

    if same_slot_all_days {
        let slots: Vec<Value> = slots_raw
            .iter()
            .filter(|raw| php::isset(raw, "from") && php::isset(raw, "to"))
            .map(|raw| json!({ "from": field(raw, "from"), "to": field(raw, "to") }))
            .collect();

        return Value::Array(slots);
    }

    let mut slots: BTreeMap<i64, Vec<Value>> = BTreeMap::new();

    for raw in slots_raw {
        if !(php::isset(raw, "from") && php::isset(raw, "to")) {
            continue;
        }

        let days: Vec<i64> = if raw.get("day") == Some(&json!("all")) {
            (0..=6).collect()
        } else {
            vec![raw.get("day").map_or(0, php::int)]
        };

        for day in days {
            let day_slots = slots.entry(day).or_default();

            let status = if raw.contains_key("status") {
                php::int(&raw["status"])
            } else {
                1
            };

            day_slots.push(json!({
                "id": format!("{day}_slot_{}", day_slots.len()),
                "from": field(raw, "from"),
                "to": field(raw, "to"),
                "status": status,
            }));
        }
    }

    // `ksort()`ed, then encoded as a list when the days run from 0 without a gap.
    if slots.keys().copied().eq(0..slots.len() as i64) {
        return Value::Array(slots.into_values().map(Value::Array).collect());
    }

    Value::Object(
        slots
            .into_iter()
            .map(|(day, day_slots)| (day.to_string(), Value::Array(day_slots)))
            .collect(),
    )
}

/// `buildTickets($ticketsRaw)`: the event's tickets, named in the current locale.
async fn build_tickets(tickets_raw: &[Map<String, Value>]) -> laravel::Result<Value> {
    let locale_code = core::load()
        .await?
        .current_locale()
        .map(|locale| locale.code.clone())
        .unwrap_or_else(translator::fallback_locale);

    let mut tickets = Map::new();

    for raw in tickets_raw {
        let reference = match raw.get("ticket").filter(|reference| !reference.is_null()) {
            Some(reference) => php_string(reference),
            None => tickets.len().to_string(),
        };

        let text = |key: &str| raw.get(key).cloned().unwrap_or(Value::Null);

        let mut ticket = Map::new();
        ticket.insert("qty".to_owned(), json!(raw.get("qty").map_or(0, php::int)));
        ticket.insert("price".to_owned(), json!(raw.get("price").map_or(0.0, php::float)));
        ticket.insert(
            "special_price".to_owned(),
            if php::isset(raw, "special_price") {
                json!(php::float(&raw["special_price"]))
            } else {
                Value::Null
            },
        );
        ticket.insert("special_price_from".to_owned(), text("special_price_from"));
        ticket.insert("special_price_to".to_owned(), text("special_price_to"));
        ticket.insert(
            locale_code.clone(),
            json!({
                "name": raw.get("name").cloned().unwrap_or_else(|| json!("")),
                "description": raw.get("description").cloned().unwrap_or_else(|| json!("")),
            }),
        );

        tickets.insert(format!("ticket_{reference}"), Value::Object(ticket));
    }

    Ok(Value::Object(tickets))
}

/// `Arr::flatten($array)`: the scalar values of nested arrays.
fn flatten(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| flatten(item, out)),
        Value::Object(map) => map.values().for_each(|item| flatten(item, out)),
        other => out.push(php_string(other)),
    }
}

/// `array_unique()` of the values, in order.
fn unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = Vec::new();

    for value in values {
        if !seen.contains(&value) {
            seen.push(value);
        }
    }

    seen
}
