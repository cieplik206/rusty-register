//! A product with what Bagisto's product model reads through its relations: its attribute values
//! (`$product->{$code}`), indices, group prices, catalog rule prices and the products a composite
//! type is built from.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::db::{Expr, IntoExpr};
use laravel::numeric::Decimal;
use laravel::time::civil;
use serde_json::Value;

use crate::attribute::attributes;
use crate::models::attribute::Attribute;
use crate::models::catalog_rule::CatalogRuleProductPrice;
use crate::models::product::{
    Product, ProductAttributeValue, ProductBundleOption, ProductBundleOptionProduct, ProductCustomerGroupPrice,
    ProductDownloadableLink, ProductGroupedProduct, ProductInventoryIndex, ProductPriceIndex,
};
use crate::support::core::{self, Core};
use crate::support::php;

/// The products a composite product is built from.
#[derive(Clone, Debug, Default)]
pub enum Children {
    #[default]
    None,
    /// `$product->variants`.
    Variants(Vec<ProductData>),
    /// `$product->grouped_products`, each with its `associated_product`.
    Grouped(Vec<(ProductGroupedProduct, ProductData)>),
    /// `$product->bundle_options`, each with its `bundle_option_products` and their `product`.
    Bundle(Vec<BundleOption>),
}

/// A bundle option with its products.
#[derive(Clone, Debug)]
pub struct BundleOption {
    pub option: ProductBundleOption,
    pub products: Vec<(ProductBundleOptionProduct, ProductData)>,
}

/// A product with the relations its type and the indexers read.
#[derive(Clone, Debug)]
pub struct ProductData {
    pub product: Product,
    /// `$product->attribute_family->custom_attributes`.
    pub attributes: Arc<Vec<Attribute>>,
    pub attribute_values: Vec<ProductAttributeValue>,
    pub price_indices: Vec<ProductPriceIndex>,
    pub inventory_indices: Vec<ProductInventoryIndex>,
    pub sale_held: bool,
    pub customer_group_prices: Vec<ProductCustomerGroupPrice>,
    pub catalog_rule_prices: Vec<CatalogRuleProductPrice>,
    /// `$product->channels->pluck('id')`.
    pub channel_ids: Vec<u32>,
    /// `$product->downloadable_links()->count()`, read for downloadable products only.
    pub downloadable_links_count: u64,
    /// `getBookingProduct($product->id)` with its tickets, read for booking products only.
    pub booking: Option<crate::booking_product::cart::LoadedBooking>,
    pub children: Children,
}

/// Loads products with their relations, reading each attribute family once.
#[derive(Default)]
pub struct Loader {
    families: HashMap<Option<u32>, Arc<Vec<Attribute>>>,
}

impl Loader {
    pub fn new() -> Self {
        Self::default()
    }

    /// `getFamilyAttributes($product->attribute_family)`, once per family.
    pub async fn family_attributes(&mut self, family_id: Option<u32>) -> laravel::Result<Arc<Vec<Attribute>>> {
        if let Some(attributes) = self.families.get(&family_id) {
            return Ok(Arc::clone(attributes));
        }

        let loaded = Arc::new(attributes::family_attributes(family_id).await?);
        self.families.insert(family_id, Arc::clone(&loaded));

        Ok(loaded)
    }

    /// The product with its relations and, for a composite type, the products it is built from.
    pub async fn load(&mut self, product: &Product) -> laravel::Result<ProductData> {
        let mut products = self.load_many(std::slice::from_ref(product)).await?;
        Ok(products.pop().expect("one input product"))
    }

    /// Loads a storefront page and all its configurable variants with one read per relation.
    pub async fn load_many(&mut self, products: &[Product]) -> laravel::Result<Vec<ProductData>> {
        let parents: Vec<_> = products
            .iter()
            .filter(|p| p.r#type == "configurable")
            .map(|p| p.id)
            .collect();
        let variants = if parents.is_empty() {
            Vec::new()
        } else {
            Product::query()
                .filter(Product::parent_id.is_in(&parents))
                .order_by(Product::id)
                .get()
                .await?
        };
        let mut all = products.to_vec();
        all.extend(variants);
        let mut loaded = self.load_flat_many(&all).await?;
        let mut by_parent: HashMap<u32, Vec<ProductData>> = HashMap::new();
        for variant in loaded.split_off(products.len()) {
            if let Some(parent) = variant.product.parent_id {
                by_parent.entry(parent).or_default().push(variant);
            }
        }
        for data in &mut loaded {
            let product = &data.product;
            data.children = match product.r#type.as_str() {
                "configurable" => Children::Variants(by_parent.get(&product.id).cloned().unwrap_or_default()),
                "grouped" => {
                    let links = ProductGroupedProduct::query()
                        .filter(ProductGroupedProduct::product_id.eq(product.id))
                        .order_by(ProductGroupedProduct::id)
                        .get()
                        .await?;

                    let mut loaded = Vec::with_capacity(links.len());
                    for link in links {
                        if let Some(associated) = Product::find(link.associated_product_id).await? {
                            let associated = self.load_flat(&associated).await?;
                            loaded.push((link, associated));
                        }
                    }

                    Children::Grouped(loaded)
                }
                "bundle" => {
                    let options = ProductBundleOption::query()
                        .filter(ProductBundleOption::product_id.eq(product.id))
                        .order_by(ProductBundleOption::id)
                        .get()
                        .await?;

                    let mut loaded = Vec::with_capacity(options.len());
                    for option in options {
                        let option_products = ProductBundleOptionProduct::query()
                            .filter(ProductBundleOptionProduct::product_bundle_option_id.eq(option.id))
                            .order_by(ProductBundleOptionProduct::id)
                            .get()
                            .await?;

                        let mut products = Vec::with_capacity(option_products.len());
                        for option_product in option_products {
                            if let Some(child) = Product::find(option_product.product_id).await? {
                                let child = self.load_flat(&child).await?;
                                products.push((option_product, child));
                            }
                        }

                        loaded.push(BundleOption { option, products });
                    }

                    Children::Bundle(loaded)
                }
                _ => Children::None,
            };
        }
        Ok(loaded)
    }

    pub async fn load_flat(&mut self, product: &Product) -> laravel::Result<ProductData> {
        Ok(self
            .load_flat_many(std::slice::from_ref(product))
            .await?
            .pop()
            .expect("one input product"))
    }

    async fn load_flat_many(&mut self, products: &[Product]) -> laravel::Result<Vec<ProductData>> {
        if products.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<_> = products.iter().map(|p| p.id).collect();
        let held = crate::inventory::holds::held(&ids).await?;
        let attribute_values = by_product(
            ProductAttributeValue::query()
                .filter(ProductAttributeValue::product_id.is_in(&ids))
                .order_by(ProductAttributeValue::id)
                .get()
                .await?,
            |row| row.product_id,
        );
        let price_indices = by_product(
            ProductPriceIndex::query()
                .filter(ProductPriceIndex::product_id.is_in(&ids))
                .order_by(ProductPriceIndex::id)
                .get()
                .await?,
            |row| row.product_id,
        );
        let inventory_indices = by_product(
            ProductInventoryIndex::query()
                .filter(ProductInventoryIndex::product_id.is_in(&ids))
                .order_by(ProductInventoryIndex::id)
                .get()
                .await?,
            |row| row.product_id,
        );
        let customer_group_prices = by_product(
            ProductCustomerGroupPrice::query()
                .filter(ProductCustomerGroupPrice::product_id.is_in(&ids))
                .order_by(ProductCustomerGroupPrice::id)
                .get()
                .await?,
            |row| row.product_id,
        );
        let catalog_rule_prices = by_product(
            CatalogRuleProductPrice::query()
                .filter(CatalogRuleProductPrice::product_id.is_in(&ids))
                .order_by(CatalogRuleProductPrice::id)
                .get()
                .await?,
            |row| row.product_id,
        );
        let mut channels: HashMap<u32, Vec<u32>> = HashMap::new();
        for row in laravel::db::query!(
            "SELECT product_id, channel_id FROM product_channels WHERE product_id IN ({...ids}) ORDER BY channel_id"
        )
        .select()
        .await?
        {
            channels
                .entry(row.try_get("product_id")?)
                .or_default()
                .push(row.try_get("channel_id")?);
        }
        let mut result = Vec::with_capacity(products.len());
        for product in products {
            result.push(ProductData {
                product: product.clone(),
                sale_held: held.contains(&product.id),
                attributes: self.family_attributes(product.attribute_family_id).await?,
                attribute_values: attribute_values.get(&product.id).cloned().unwrap_or_default(),
                price_indices: price_indices.get(&product.id).cloned().unwrap_or_default(),
                inventory_indices: inventory_indices.get(&product.id).cloned().unwrap_or_default(),
                customer_group_prices: customer_group_prices.get(&product.id).cloned().unwrap_or_default(),
                catalog_rule_prices: catalog_rule_prices.get(&product.id).cloned().unwrap_or_default(),
                channel_ids: channels.get(&product.id).cloned().unwrap_or_default(),
                downloadable_links_count: if product.r#type == "downloadable" {
                    ProductDownloadableLink::query()
                        .filter(ProductDownloadableLink::product_id.eq(product.id))
                        .count()
                        .await?
                } else {
                    0
                },
                booking: if product.r#type == "booking" {
                    crate::booking_product::cart::LoadedBooking::of(product.id).await?
                } else {
                    None
                },
                children: Children::None,
            });
        }
        Ok(result)
    }
}

fn by_product<T>(rows: Vec<T>, id: impl Fn(&T) -> u32) -> HashMap<u32, Vec<T>> {
    let mut groups = HashMap::<_, Vec<_>>::new();
    for row in rows {
        groups.entry(id(&row)).or_default().push(row);
    }
    groups
}

/// `$product->channels->pluck('id')`.
pub async fn product_channel_ids(product_id: u32) -> laravel::Result<Vec<u32>> {
    laravel::db::table("product_channels")
        .filter(laravel::db::col("product_id").eq(product_id))
        .order_by("channel_id")
        .pluck("channel_id")
        .await
}

/// `$attributeValue[$attribute->column_name]`: one column of a stored value, as Eloquent reads it.
pub fn column_value(value: &ProductAttributeValue, column: &str) -> Value {
    match column {
        "text_value" => value.text_value.clone().map_or(Value::Null, Value::String),
        "boolean_value" => value.boolean_value.map_or(Value::Null, Value::Bool),
        "integer_value" => value.integer_value.map_or(Value::Null, Value::from),
        "float_value" => value.float_value.as_ref().map_or(Value::Null, decimal_value),
        "datetime_value" => value.datetime_value.map_or(Value::Null, |timestamp| {
            let zoned = timestamp
                .in_tz(&php::timezone())
                .unwrap_or_else(|_| timestamp.in_tz("UTC").expect("UTC"));
            Value::String(php::date("Y-m-d H:i:s", &zoned))
        }),
        "date_value" => value
            .date_value
            .map_or(Value::Null, |date| Value::String(date.to_string())),
        "json_value" => value.json_value.clone().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// A decimal as a JSON number.
pub fn decimal_value(decimal: &Decimal) -> Value {
    decimal
        .to_f64()
        .and_then(serde_json::Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

/// PHP's `empty()` of a value read from the database.
pub fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(flag) => !flag,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty() || text == "0",
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
    }
}

/// `Product::getCustomAttributeValueFor($attribute, $channelCode, $localeCode)` over the loaded
/// attribute values.
pub fn attribute_value_for(
    values: &[ProductAttributeValue],
    attribute: &Attribute,
    channel: Option<&str>,
    locale: Option<&str>,
    core: &Core,
) -> Value {
    let column = attribute.column_name();
    let of_attribute = || values.iter().filter(|value| value.attribute_id == attribute.id);
    let default_locale = || {
        core.default_channel()
            .and_then(|channel| core.channel_default_locale(channel))
            .map(|locale| locale.code.clone())
    };

    let found = if attribute.value_per_channel {
        if attribute.value_per_locale {
            let found =
                of_attribute().find(|value| value.channel.as_deref() == channel && value.locale.as_deref() == locale);

            if found.is_none_or(|value| is_empty(&column_value(value, column))) {
                let default_channel = core.default_channel_code().map(str::to_owned);
                let default_locale = default_locale();

                of_attribute().find(|value| {
                    value.channel == default_channel && value.locale.is_some() && value.locale == default_locale
                })
            } else {
                found
            }
        } else {
            of_attribute().find(|value| value.channel.as_deref() == channel)
        }
    } else if attribute.value_per_locale {
        let found = of_attribute().find(|value| value.locale.as_deref() == locale);

        if found.is_none_or(|value| is_empty(&column_value(value, column))) {
            let default_locale = default_locale();

            of_attribute().find(|value| value.locale.is_some() && value.locale == default_locale)
        } else {
            found
        }
    } else {
        of_attribute().next()
    };

    match found.map(|value| column_value(value, column)) {
        Some(value) if !value.is_null() => value,
        _ => attribute.default_value.map_or(Value::Null, Value::from),
    }
}

impl ProductData {
    /// The family attribute of the code.
    pub fn attribute(&self, code: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|attribute| attribute.code == code)
    }

    /// `$product->getCustomAttributeValueFor($attribute, $channel, $locale)`.
    pub fn value_for(&self, attribute: &Attribute, channel: Option<&str>, locale: Option<&str>) -> Value {
        attribute_value_for(&self.attribute_values, attribute, channel, locale, &current_core())
    }

    /// `$product->{$code}`: the value in the requested channel and locale, `null` for a code
    /// outside the product's family.
    pub fn value(&self, code: &str) -> Value {
        let Some(attribute) = self.attribute(code) else {
            return Value::Null;
        };

        let core = current_core();
        let channel = core.requested_channel_code();
        let locale = core.requested_locale_code_in_requested_channel();

        attribute_value_for(
            &self.attribute_values,
            attribute,
            channel.as_deref(),
            Some(&locale),
            &core,
        )
    }

    /// `$product->{$code}` as a number, `None` when empty.
    pub fn number(&self, code: &str) -> Option<f64> {
        to_number(&self.value(code))
    }

    /// `(float) $product->{$code}`, `0` when empty.
    pub fn float(&self, code: &str) -> f64 {
        self.number(code).unwrap_or(0.0)
    }

    /// `$product->price`, `0` for `null` as PHP's arithmetic reads it.
    pub fn price(&self) -> f64 {
        self.float("price")
    }

    /// Whether `$product->{$code}` is truthy.
    pub fn flag(&self, code: &str) -> bool {
        !is_empty(&self.value(code))
    }

    /// `$product->{$code}` as text.
    pub fn text(&self, code: &str) -> Option<String> {
        match self.value(code) {
            Value::Null => None,
            Value::String(text) => Some(text),
            other => Some(core::config::display(&other)),
        }
    }

    /// `$product->{$code}` as a date.
    pub fn date(&self, code: &str) -> Option<civil::Date> {
        self.text(code)
            .and_then(|text| php::parse_date(&text))
            .map(|date| date.date())
    }

    /// `$product->isAvailableInChannel($channelId)`.
    pub fn is_available_in_channel(&self, channel_id: Option<u32>) -> bool {
        let channel_id = channel_id.or_else(|| current_core().current_channel().map(|channel| channel.id));

        channel_id.is_some_and(|channel_id| self.channel_ids.contains(&channel_id))
    }

    /// The products a configurable product is built from.
    pub fn variants(&self) -> &[ProductData] {
        match &self.children {
            Children::Variants(variants) => variants,
            _ => &[],
        }
    }

    /// The grouped product's links with their associated products.
    pub fn grouped_products(&self) -> &[(ProductGroupedProduct, ProductData)] {
        match &self.children {
            Children::Grouped(grouped) => grouped,
            _ => &[],
        }
    }

    /// The bundle's options with their products.
    pub fn bundle_options(&self) -> &[BundleOption] {
        match &self.children {
            Children::Bundle(options) => options,
            _ => &[],
        }
    }
}

/// A value read as PHP's numeric conversion reads it, `None` when it is not a number.
pub fn to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse().ok(),
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        _ => None,
    }
}

/// The current `core()`, booted for the application URL outside a request.
pub fn current_core() -> Arc<Core> {
    core::try_current().expect("core() is loaded before products are read")
}

/// A request or attribute value as Eloquent binds it to a column. Numbers and booleans go as text
/// (`1`, `0`), like PDO's untyped PostgreSQL parameters, so the column's type reads them.
pub fn sql_value(value: &Value) -> Expr {
    match value {
        Value::Null => Option::<String>::None.into_expr(),
        Value::Bool(flag) => if *flag { "1" } else { "0" }.into_expr(),
        Value::Number(number) => number.to_string().into_expr(),
        Value::String(text) => text.clone().into_expr(),
        other => other.to_string().into_expr(),
    }
}
