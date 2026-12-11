//! `validateRow()`, `getValidationRules()`, `validateImages()`, the URL key checks and the
//! validation state chunked and queued validation carry between chunks.

use std::sync::LazyLock;

use laravel::db::{self, col};
use serde_json::{Map, Value, json};

use super::php::{self, parse_options};
use super::{
    Base, ERROR_DUPLICATE_URL_KEY, ERROR_IMAGE_NOT_FILE, ERROR_IMAGE_NOT_FOUND, ERROR_IMAGE_NOT_URL,
    ERROR_INVALID_ATTRIBUTE_FAMILY_CODE, ERROR_INVALID_TYPE, ERROR_SKU_NOT_FOUND_FOR_DELETE,
    ERROR_SUPER_ATTRIBUTE_CODE_NOT_FOUND, PRODUCT_TYPE_BUNDLE, PRODUCT_TYPE_CONFIGURABLE, PRODUCT_TYPE_DOWNLOADABLE,
    PRODUCT_TYPE_GROUPED, Products, Row, images, loosely_equal, message,
};
use crate::data_transfer::error::sprintf;
use crate::data_transfer::import::IMAGE_SOURCE_URL;
use crate::data_transfer::source::{php_string, php_truthy};
use crate::data_transfer::validator::{self, Rule};
use crate::models::attribute::Attribute;
use crate::product::types::PRODUCT_TYPES;
use crate::support::php as php_support;
use crate::support::translator::trans;

/// `Flat::LENGTH_LIMITED_ATTRIBUTES`.
const LENGTH_LIMITED_ATTRIBUTES: [&str; 4] = ["name", "product_number", "sku", "url_key"];

/// The rules of a row's columns, in the order `Validator::make()` checks them.
pub(super) type Rules = Vec<(String, Vec<Rule>)>;

/// The rules of each field of an option, for every option alike (`bundle_options.*.name`).
type FieldRules = Vec<(&'static str, Vec<Rule>)>;

impl Products {
    /// `validateRow($rowData, $rowNumber)`.
    pub async fn validate_row(&mut self, base: &mut Base, row: &Row, row_number: i64) -> laravel::Result<bool> {
        if base.already_validated(row_number) {
            return Ok(!base.errors.is_row_invalid(row_number));
        }

        if base.is_delete() {
            if !self.sku_storage.has(&php::text(row, "sku")?) {
                base.skip_row(row_number, ERROR_SKU_NOT_FOUND_FOR_DELETE, None, None);

                return Ok(false);
            }

            return Ok(true);
        }

        let product_type = php::text(row, "type")?;

        if product_type == PRODUCT_TYPE_DOWNLOADABLE || !PRODUCT_TYPES.contains(&product_type.as_str()) {
            base.skip_row(row_number, ERROR_INVALID_TYPE, Some("type"), None);

            return Ok(false);
        }

        if self.family(php::key(row, "attribute_family_code")?).is_none() {
            base.skip_row(
                row_number,
                ERROR_INVALID_ATTRIBUTE_FAMILY_CODE,
                Some("attribute_family_code"),
                None,
            );

            return Ok(false);
        }

        let family_code = php::text(row, "attribute_family_code")?;
        let cache_key = (product_type.clone(), family_code.clone());

        if !self.type_family_validation_rules.contains_key(&cache_key) {
            let rules = self.validation_rules(row, &product_type, &family_code).await?;

            self.type_family_validation_rules.insert(cache_key.clone(), rules);
        }

        for failure in validator::validate(row, &self.type_family_validation_rules[&cache_key]) {
            base.skip_row(
                row_number,
                &failure.code,
                Some(&failure.attribute),
                Some(&failure.message),
            );
        }

        self.claim_url_key(base, row, row_number)?;

        self.validate_options(base, row, row_number, &product_type)?;

        if product_type == PRODUCT_TYPE_CONFIGURABLE {
            let family_attributes = self.type_family_attributes(&product_type, &family_code).await?;

            for variant in php::text_or_empty(row, "configurable_variants").split('|') {
                for super_attribute in parse_options(variant).keys().filter(|key| *key != "sku") {
                    if !family_attributes
                        .iter()
                        .any(|attribute| attribute.code == *super_attribute)
                    {
                        base.skip_row(
                            row_number,
                            ERROR_SUPER_ATTRIBUTE_CODE_NOT_FOUND,
                            Some("configurable_variants"),
                            Some(&sprintf(
                                &message(ERROR_SUPER_ATTRIBUTE_CODE_NOT_FOUND),
                                &[super_attribute, &family_code],
                            )),
                        );
                    }
                }
            }
        }

        self.validate_images(base, row, row_number).await?;

        Ok(!base.errors.is_row_invalid(row_number))
    }

    /// The first row to use a URL key claims it; a later row giving it to another SKU fails.
    fn claim_url_key(&mut self, base: &mut Base, row: &Row, row_number: i64) -> laravel::Result<()> {
        let url_key = php::text(row, "url_key")?;
        let sku = php::key(row, "sku")?;

        match self.url_keys.get(&url_key) {
            Some(claimed) if !loosely_equal(&claimed["sku"], sku) => {
                let message = sprintf(
                    &message(ERROR_DUPLICATE_URL_KEY),
                    &[&url_key, &php_string(&claimed["sku"])],
                );

                base.skip_row(row_number, ERROR_DUPLICATE_URL_KEY, Some("url_key"), Some(&message));
            }
            _ => {
                self.url_keys
                    .insert(url_key, json!({ "sku": sku, "row_number": row_number }));
            }
        }

        Ok(())
    }

    /// The options a bundle, grouped or configurable product lists, or the customer group prices
    /// of any other, each checked with the rules of its kind (`Validator::make($optionsData, ..)`).
    fn validate_options(&self, base: &mut Base, row: &Row, row_number: i64, product_type: &str) -> laravel::Result<()> {
        let sometimes_required = |more: Vec<Rule>| [vec![Rule::Sometimes, Rule::Required], more].concat();

        let (group, field_rules, options): (&str, FieldRules, Vec<Map<String, Value>>) = match product_type {
            PRODUCT_TYPE_BUNDLE => (
                "bundle_options",
                vec![
                    ("name", sometimes_required(vec![])),
                    (
                        "type",
                        sometimes_required(vec![Rule::In(
                            ["select", "radio", "checkbox", "multiselect"]
                                .map(str::to_owned)
                                .to_vec(),
                        )]),
                    ),
                    ("required", sometimes_required(vec![Rule::Boolean])),
                    ("sku", sometimes_required(vec![])),
                    ("price", sometimes_required(vec![decimal()])),
                    ("qty", sometimes_required(vec![Rule::Integer])),
                    ("default", sometimes_required(vec![Rule::Boolean])),
                ],
                php::text_or_empty(row, "bundle_options")
                    .split('|')
                    .map(parse_options)
                    .collect(),
            ),
            PRODUCT_TYPE_GROUPED => {
                let mut options = Vec::new();

                for associated in php::text_or_empty(row, "associated_skus").split(',') {
                    let mut parts = associated.split('=');
                    let sku = parts.next().unwrap_or_default();
                    let qty = parts.next().ok_or_else(|| php::undefined_key("1"))?;

                    let mut option = Map::new();
                    option.insert("sku".to_owned(), json!(sku));
                    option.insert("qty".to_owned(), json!(qty));
                    options.push(option);
                }

                (
                    "associated_skus",
                    vec![
                        ("sku", sometimes_required(vec![])),
                        ("qty", sometimes_required(vec![Rule::Integer])),
                    ],
                    options,
                )
            }
            PRODUCT_TYPE_CONFIGURABLE => (
                "configurable_variants",
                vec![("sku", sometimes_required(vec![]))],
                php::text_or_empty(row, "configurable_variants")
                    .split('|')
                    .map(parse_options)
                    .collect(),
            ),
            _ => (
                "customer_group_prices",
                vec![
                    ("group", sometimes_required(vec![])),
                    ("qty", sometimes_required(vec![Rule::Integer])),
                    (
                        "type",
                        sometimes_required(vec![Rule::In(["fixed", "discount"].map(str::to_owned).to_vec())]),
                    ),
                    ("price", sometimes_required(vec![decimal()])),
                ],
                php::text_or_empty(row, "customer_group_prices")
                    .split('|')
                    .map(parse_options)
                    .collect(),
            ),
        };

        // The wildcard rules (`bundle_options.*.name`) expanded over the options, rule by rule.
        let mut data = Map::new();

        for (index, option) in options.iter().enumerate() {
            for (key, value) in option {
                data.insert(format!("{group}.{index}.{key}"), value.clone());
            }
        }

        let rules: Rules = field_rules
            .iter()
            .flat_map(|(field, rules)| {
                (0..options.len()).map(move |index| (format!("{group}.{index}.{field}"), rules.clone()))
            })
            .collect();

        for failure in validator::validate(&data, &rules) {
            base.skip_row(
                row_number,
                &failure.code,
                Some(&failure.attribute),
                Some(&failure.message),
            );
        }

        Ok(())
    }

    /// `getValidationRules($rowData)`: the rules of the type's and family's attributes. The
    /// closure of a unique attribute reads the row these rules were made for, which PHP then keeps
    /// for every later row of the type and family, so its outcome is known here.
    async fn validation_rules(&mut self, row: &Row, product_type: &str, family_code: &str) -> laravel::Result<Rules> {
        let mut rules: Rules = vec![
            ("sku".to_owned(), vec![Rule::Required, Rule::Max(255.0), slug()]),
            ("url_key".to_owned(), vec![Rule::Required, Rule::Max(255.0), slug()]),
            ("special_price_from".to_owned(), vec![Rule::Nullable, Rule::Date]),
            (
                "special_price_to".to_owned(),
                vec![
                    Rule::Nullable,
                    Rule::Date,
                    Rule::AfterOrEqual("special_price_from".to_owned()),
                ],
            ),
            (
                "special_price".to_owned(),
                vec![Rule::Nullable, decimal(), Rule::Lt("price".to_owned())],
            ),
        ];

        let attributes = self.type_family_attributes(product_type, family_code).await?;

        for attribute in attributes.iter() {
            if matches!(attribute.code.as_str(), "sku" | "url_key") {
                continue;
            }

            let position = rules.iter().position(|(code, _)| *code == attribute.code);

            let mut validations = match position {
                Some(position) => rules[position].1.clone(),
                None => vec![if attribute.is_required {
                    Rule::Required
                } else {
                    Rule::Nullable
                }],
            };

            if LENGTH_LIMITED_ATTRIBUTES.contains(&attribute.code.as_str()) {
                validations.push(Rule::Max(255.0));
            }

            if attribute.r#type == "text"
                && let Some(validation) = attribute
                    .validation
                    .as_deref()
                    .filter(|validation| php_truthy(&json!(validation)))
            {
                validations.push(match validation {
                    "decimal" => decimal(),
                    "regex" => Rule::Pattern(php_support::regex(attribute.regex.as_deref().unwrap_or_default())),
                    "numeric" => Rule::Numeric,
                    "email" => Rule::Email,
                    "url" => Rule::Url,
                    "integer" => Rule::Integer,
                    "string" => Rule::String,
                    "boolean" => Rule::Boolean,
                    "date" => Rule::Date,
                    other => {
                        return Err(laravel::Error::msg(format!(
                            "Method Illuminate\\Validation\\Validator::validate{}{} does not exist.",
                            other.get(..1).unwrap_or_default().to_uppercase(),
                            other.get(1..).unwrap_or_default()
                        )));
                    }
                });
            }

            if attribute.r#type == "price" {
                validations.push(decimal());
            }

            if attribute.is_unique {
                validations.push(Rule::Closure {
                    passes: !self.unique_value_taken(attribute, row).await?,
                    message: trans(
                        "admin::app.catalog.products.index.already-taken",
                        &[("name", ":attribute")],
                    ),
                });
            }

            match position {
                Some(position) => rules[position].1 = validations,
                None => rules.push((attribute.code.clone(), validations)),
            }
        }

        Ok(rules)
    }

    /// The unique attribute's closure: another product already has the value the row gives it.
    async fn unique_value_taken(&self, attribute: &Attribute, row: &Row) -> laravel::Result<bool> {
        let Some(product) = self.sku_storage.get(&php::text_or_empty(row, "sku")) else {
            return Ok(false);
        };

        let column = attribute.column_name();

        let query = db::table("product_attribute_values")
            .filter(col("attribute_id").eq(attribute.id))
            .filter(col("product_attribute_values.product_id").ne(product.id));

        let query = match row.get(&attribute.code) {
            None | Some(Value::Null) => query.filter(col(column).is_null()),
            Some(value) => query.filter(col(column).eq(php_string(value))),
        };

        Ok(query.count().await? > 0)
    }

    /// `validateImages($rowData, $rowNumber)`: links when the import's images are links, else
    /// files that are where the import keeps its images.
    async fn validate_images(&self, base: &mut Base, row: &Row, row_number: i64) -> laravel::Result<()> {
        if php::is_empty(row, "images") {
            return Ok(());
        }

        let expects_urls = base.import.image_source == IMAGE_SOURCE_URL;

        for image in php::text_or_empty(row, "images").split(',').map(php::trim) {
            if !php_truthy(&json!(image)) {
                continue;
            }

            if images::is_remote_image(image) != expects_urls {
                let code = if expects_urls {
                    ERROR_IMAGE_NOT_URL
                } else {
                    ERROR_IMAGE_NOT_FILE
                };

                base.skip_row(
                    row_number,
                    code,
                    Some("images"),
                    Some(&sprintf(&message(code), &[image])),
                );

                continue;
            }

            if !expects_urls && images::resolve_image(&base.import, image, &Map::new()).await?.is_none() {
                base.skip_row(
                    row_number,
                    ERROR_IMAGE_NOT_FOUND,
                    Some("images"),
                    Some(&sprintf(&message(ERROR_IMAGE_NOT_FOUND), &[image])),
                );
            }
        }

        Ok(())
    }

    /// `checkForDuplicateUrlKeys()`: a URL key the file claims that another product already has,
    /// compared without case, fails the row that claimed it.
    pub async fn check_for_duplicate_url_keys(&mut self, base: &mut Base) -> laravel::Result<()> {
        if self.url_keys.is_empty() {
            return Ok(());
        }

        let mut url_keys_by_lower_case: Map<String, Value> = Map::new();

        for url_key in self.url_keys.keys() {
            url_keys_by_lower_case.insert(url_key.to_lowercase(), json!(url_key));
        }

        let lower_case_keys: Vec<String> = url_keys_by_lower_case.keys().cloned().collect();
        let skus: Vec<String> = self
            .url_keys
            .values()
            .map(|claimed| php_string(&claimed["sku"]))
            .collect();

        let products = db::table("products")
            .left_join(
                "product_attribute_values",
                col("products.id").eq(col("product_attribute_values.product_id")),
            )
            .left_join(
                "attributes",
                col("product_attribute_values.attribute_id").eq(col("attributes.id")),
            )
            .filter(col("attributes.code").eq("url_key"))
            .filter(db::raw!(
                "LOWER(product_attribute_values.text_value) in ({...lower_case_keys})"
            ))
            .filter(col("products.sku").is_not_in(&skus))
            .select(["product_attribute_values.text_value as url_key", "products.sku"])
            .get::<UrlKeyProduct>()
            .await?;

        for product in products {
            let product_url_key = product.url_key.unwrap_or_default();

            let Some(url_key) = url_keys_by_lower_case
                .get(&product_url_key.to_lowercase())
                .map(php_string)
            else {
                continue;
            };

            let row_number = self.url_keys[&url_key]["row_number"].as_i64().unwrap_or_default();

            base.skip_row(
                row_number,
                ERROR_DUPLICATE_URL_KEY,
                Some("url_key"),
                Some(&sprintf(
                    &message(ERROR_DUPLICATE_URL_KEY),
                    &[&product_url_key, &product.sku],
                )),
            );
        }

        Ok(())
    }

    /// `captureValidationState()`.
    pub fn capture_validation_state(&self) -> Value {
        json!({ "url_keys": self.url_keys, "checked_url_keys": self.checked_url_keys })
    }

    /// `restoreValidationState($state)`.
    pub fn restore_validation_state(&mut self, state: &Value) {
        self.url_keys = state["url_keys"].as_object().cloned().unwrap_or_default();
        self.checked_url_keys = usize::try_from(php::int(&state["checked_url_keys"])).unwrap_or_default();
    }

    /// `afterChunkValidated()`: the URL keys the chunk claimed checked against the products.
    pub async fn after_chunk_validated(&mut self, base: &mut Base) -> laravel::Result<()> {
        let pending: Map<String, Value> = self
            .url_keys
            .iter()
            .skip(self.checked_url_keys)
            .map(|(url_key, claimed)| (url_key.clone(), claimed.clone()))
            .collect();

        if pending.is_empty() {
            return Ok(());
        }

        let accumulated = std::mem::replace(&mut self.url_keys, pending);

        let checked = self.check_for_duplicate_url_keys(base).await;

        self.url_keys = accumulated;
        self.checked_url_keys = self.url_keys.len();

        checked
    }

    /// `uniqueRowContext($rowData)`.
    pub fn unique_row_context(&self, row: &Row) -> Value {
        json!({ "sku": row.get("sku").cloned().unwrap_or(Value::Null) })
    }

    /// `duplicateValueMessage($column, $value, $context)`.
    pub fn duplicate_value_message(&self, _column: &str, value: &str, context: &Value) -> Option<String> {
        Some(sprintf(
            &message(ERROR_DUPLICATE_URL_KEY),
            &[value, &php_string(&context["sku"])],
        ))
    }
}

/// A product with a URL key another row of the file claims.
#[derive(db::FromRow)]
struct UrlKeyProduct {
    url_key: Option<String>,
    sku: String,
}

/// `new Decimal`.
fn decimal() -> Rule {
    static PATTERN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^\d*(\.\d{1,4})?$").expect("valid pattern"));

    Rule::Object {
        class: "Webkul\\Core\\Rules\\Decimal",
        passes: |value| PATTERN.is_match(value),
        message: "core::validation.decimal",
    }
}

/// `new Slug`.
fn slug() -> Rule {
    static PATTERN: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[\p{L}\p{M}\p{N}]+(?:-[\p{L}\p{M}\p{N}]+)*$").expect("valid pattern"));

    Rule::Object {
        class: "Webkul\\Core\\Rules\\Slug",
        passes: |value| PATTERN.is_match(value),
        message: "core::validation.slug",
    }
}
