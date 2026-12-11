//! Port of `packages/Webkul/Product/src/Helpers/ConfigurableOption.php`.

use std::collections::BTreeMap;

use laravel::db::{self, col};
use serde_json::{Map, Value, json};

use crate::image_cache::{self, SWATCH_IMAGES};
use crate::models::attribute::{Attribute, AttributeOption};
use crate::models::product::Product;
use crate::product::configurable::super_attributes_of;
use crate::product::data::Loader;
use crate::product::type_instance::type_instance;
use crate::product::{prices, product_video};
use crate::support::translator;

/// Variant product ids keyed by attribute option id, keyed by super attribute id.
pub type AttributeOptionsData = BTreeMap<u32, BTreeMap<u32, Vec<u32>>>;

/// `getAllowedVariants($product)`: the product's saleable variants.
pub async fn get_allowed_variants(product: &Product) -> laravel::Result<Vec<Product>> {
    let mut allowed = Vec::new();

    for variant in Product::query()
        .filter(Product::parent_id.eq(product.id))
        .order_by(Product::id)
        .get()
        .await?
    {
        if type_instance(&variant).is_saleable().await? {
            allowed.push(variant);
        }
    }

    Ok(allowed)
}

/// Port of `ConfigurableOption::getConfigurationConfig`: what the storefront's configurable
/// options read, the super attributes with their options, each variant's options, prices, images
/// and videos, merged with the product's own prices.
pub async fn get_configuration_config(product: &Product) -> laravel::Result<Value> {
    let allowed = get_allowed_variants(product).await?;
    let (options, index) = get_options(product, &allowed).await?;

    let mut loader = Loader::new();
    let mut variant_prices = Map::new();
    let mut variant_images = Map::new();
    let mut variant_videos = Map::new();

    for variant in &allowed {
        let id = variant.id.to_string();
        let data = loader.load(variant).await?;

        variant_prices.insert(id.clone(), prices::product_prices(&data).await?);
        variant_images.insert(
            id.clone(),
            serde_json::to_value(super::product_image::get_gallery_images(Some(variant)).await?)?,
        );
        variant_videos.insert(id, Value::Array(product_video::get_videos(Some(variant)).await?));
    }

    let mut config = Map::new();
    config.insert(
        "attributes".to_owned(),
        Value::Array(get_attributes_data(product, &options, true).await?),
    );
    config.insert("index".to_owned(), php_array(index));
    config.insert("variant_prices".to_owned(), php_array(variant_prices));
    config.insert("variant_images".to_owned(), php_array(variant_images));
    config.insert("variant_videos".to_owned(), php_array(variant_videos));

    if let Value::Object(prices) = prices::product_prices(&loader.load(product).await?).await? {
        config.extend(prices);
    }

    Ok(Value::Object(config))
}

/// A PHP array keyed by ids as `json_encode` writes it: `[]` when empty.
fn php_array(map: Map<String, Value>) -> Value {
    if map.is_empty() {
        Value::Array(Vec::new())
    } else {
        Value::Object(map)
    }
}

/// `getOptions($currentProduct, $allowedProducts)`: the variants of each super attribute's
/// options, and `index`, each variant's option of every super attribute.
pub async fn get_options(
    product: &Product,
    allowed_products: &[Product],
) -> laravel::Result<(AttributeOptionsData, Map<String, Value>)> {
    let mut options = AttributeOptionsData::new();
    let mut index = Map::new();

    let allow_attributes = super_attributes_of(product).await?;

    for variant in allowed_products {
        for attribute in &allow_attributes {
            let value: Option<u32> = db::table("product_attribute_values")
                .filter(col("product_id").eq(variant.id))
                .filter(col("attribute_id").eq(attribute.id))
                .value(attribute.column_name())
                .await?
                .flatten();

            if let Some(value) = value {
                options
                    .entry(attribute.id)
                    .or_default()
                    .entry(value)
                    .or_default()
                    .push(variant.id);
            }

            index
                .entry(variant.id.to_string())
                .or_insert_with(|| Value::Object(Map::new()))[attribute.id.to_string()] = json!(value);
        }
    }

    Ok((options, index))
}

/// `app(ConfigurableOption::class)->getAttributesData($product, $options, $withImageUrls)`: each
/// super attribute with its options, an image swatch carrying its `swatch_image` urls through the
/// theme's swatch images when `with_image_urls` is set (PHP's default), and its stored file
/// otherwise.
pub async fn get_attributes_data(
    product: &Product,
    options: &AttributeOptionsData,
    with_image_urls: bool,
) -> laravel::Result<Vec<Value>> {
    let locale = translator::locale();
    let mut attributes = Vec::new();

    for attribute in super_attributes_of(product).await? {
        let name: Option<String> = db::table("attribute_translations")
            .filter(col("attribute_id").eq(attribute.id))
            .filter(col("locale").eq(locale.as_str()))
            .value::<Option<String>>("name")
            .await?
            .flatten();

        attributes.push(json!({
            "id": attribute.id,
            "code": attribute.code,
            "label": name.filter(|name| !name.is_empty()).unwrap_or_else(|| attribute.admin_name.clone()),
            "swatch_type": attribute.swatch_type,
            "options": attribute_options_data(&attribute, options, with_image_urls, &locale).await?,
        }));
    }

    Ok(attributes)
}

/// `getAttributeOptionsData($attribute, $options, $withImageUrls)`: the attribute's options some
/// allowed variant has, by sort order.
async fn attribute_options_data(
    attribute: &Attribute,
    options: &AttributeOptionsData,
    with_image_urls: bool,
    locale: &str,
) -> laravel::Result<Vec<Value>> {
    let mut attribute_options = AttributeOption::query()
        .filter(AttributeOption::attribute_id.eq(attribute.id))
        .order_by(AttributeOption::id)
        .get()
        .await?;

    attribute_options.sort_by_key(|option| option.sort_order);

    let is_image = attribute.swatch_type.as_deref() == Some("image");
    let mut options_data = Vec::new();

    for attribute_option in attribute_options {
        let Some(products) = options
            .get(&attribute.id)
            .and_then(|attribute_options| attribute_options.get(&attribute_option.id))
        else {
            continue;
        };

        let translation = db::table("attribute_option_translations")
            .filter(col("attribute_option_id").eq(attribute_option.id))
            .filter(col("locale").eq(locale))
            .select(["label", "swatch_alt"])
            .first::<(Option<String>, Option<String>)>()
            .await?;
        let (label, swatch_alt) = translation.unwrap_or_default();

        let label = label
            .filter(|label| !label.is_empty())
            .or_else(|| attribute_option.admin_name.clone());

        let mut option_data = json!({
            "id": attribute_option.id,
            "label": label,
            "swatch_value": if is_image {
                json!(attribute_option.swatch_value_url().await?)
            } else {
                json!(attribute_option.swatch_value)
            },
            "swatch_alt": swatch_alt,
            "products": products,
        });

        if with_image_urls {
            let swatch_image = match attribute_option.swatch_value.as_deref() {
                Some(path) if is_image && !path.is_empty() => {
                    let mut urls = image_cache::image_urls(path, Some(SWATCH_IMAGES)).await?;
                    let alt = swatch_alt.filter(|alt| !alt.is_empty()).or(label);

                    urls.entry("alt").or_insert(json!(alt));

                    Value::Object(urls)
                }
                _ => Value::Null,
            };

            if let Some(small) = swatch_image.get("small_image_url") {
                option_data["swatch_value"] = small.clone();
            }

            option_data["swatch_image"] = swatch_image;
        }

        options_data.push(option_data);
    }

    Ok(options_data)
}

/// Options a storefront may display, including sizes currently unavailable to purchase.
pub async fn display_configuration(data: &crate::product::data::ProductData) -> laravel::Result<Value> {
    use crate::product::card_family::ListedUnavailableVariant;
    use crate::product::types;
    use std::collections::HashSet;

    let attributes = super_attributes_of(&data.product).await?;
    let variants = data.variants();
    let ids: Vec<_> = variants.iter().map(|variant| variant.product.id).collect();
    let listed: HashSet<_> = ListedUnavailableVariant::query()
        .filter(ListedUnavailableVariant::product_id.is_in(ids))
        .pluck(ListedUnavailableVariant::product_id)
        .await?
        .into_iter()
        .collect();
    let mut options = AttributeOptionsData::new();
    let mut index = Map::new();
    let mut states = Map::new();
    for variant in variants {
        let id = variant.product.id;
        if !variant.is_available_in_channel(None) || (!variant.flag("status") && !listed.contains(&id)) {
            continue;
        }
        let mut values = Map::new();
        for attribute in &attributes {
            let option = variant
                .value(&attribute.code)
                .as_u64()
                .and_then(|id| u32::try_from(id).ok());
            if let Some(option) = option {
                options
                    .entry(attribute.id)
                    .or_default()
                    .entry(option)
                    .or_default()
                    .push(id);
            }
            values.insert(attribute.id.to_string(), json!(option));
        }
        let available = types::is_saleable(variant);
        let mut state = json!({"available": available, "quantity": types::total_quantity(variant)});
        if !available {
            state["prices"] = prices::product_prices(variant).await?;
            state["images"] = json!(super::product_image::get_gallery_images(Some(&variant.product)).await?);
        }
        states.insert(id.to_string(), state);
        index.insert(id.to_string(), Value::Object(values));
    }

    Ok(json!({
        "attributes": get_attributes_data(&data.product, &options, true).await?,
        "index": index,
        "variants": states,
    }))
}
