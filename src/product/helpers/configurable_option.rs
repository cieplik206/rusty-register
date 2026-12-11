//! Port of `packages/Webkul/Product/src/Helpers/ConfigurableOption.php`.

use std::collections::{BTreeMap, HashMap};

use serde_json::{Map, Value, json};

use super::product_image::VariantMedia;
use crate::image_cache::{self, SWATCH_IMAGES};
use crate::models::attribute::{Attribute, AttributeOption, AttributeOptionTranslation, AttributeTranslation};
use crate::models::product::Product;
use crate::product::configurable::super_attributes_of;
use crate::product::data::{Loader, ProductData};

use crate::product::{prices, types};
use crate::support::translator;

/// Variant product ids keyed by attribute option id, keyed by super attribute id.
pub type AttributeOptionsData = BTreeMap<u32, BTreeMap<u32, Vec<u32>>>;

/// `getAllowedVariants($product)`: the product's saleable variants.
pub async fn get_allowed_variants(product: &Product) -> laravel::Result<Vec<Product>> {
    let data = Loader::new().load(product).await?;
    Ok(data
        .variants()
        .iter()
        .filter(|v| types::is_saleable(v))
        .map(|v| v.product.clone())
        .collect())
}

/// Port of `ConfigurableOption::getConfigurationConfig`: what the storefront's configurable
/// options read, the super attributes with their options, each variant's options, prices, images
/// and videos, merged with the product's own prices.
pub async fn get_configuration_config(product: &Product) -> laravel::Result<Value> {
    let data = Loader::new().load(product).await?;
    let media = VariantMedia::load(&data).await?;
    configuration(&data, &media).await
}

pub(crate) async fn configurations(data: &ProductData) -> laravel::Result<(Value, Value)> {
    let media = VariantMedia::load(data).await?;
    Ok((display(data, &media).await?, configuration(data, &media).await?))
}

async fn configuration(data: &ProductData, media: &VariantMedia) -> laravel::Result<Value> {
    let product = &data.product;
    let allowed: Vec<_> = data.variants().iter().filter(|v| types::is_saleable(v)).collect();
    let attributes = super_attributes_of(product).await?;
    let (options, index) = loaded_options(&attributes, &allowed);
    let mut variant_prices = Map::new();
    let mut variant_images = Map::new();
    let mut variant_videos = Map::new();
    let context = prices::StorefrontPrices::load().await?;
    for variant in allowed {
        let id = variant.product.id;
        variant_prices.insert(id.to_string(), prices::product_prices_for(variant, &context));
        variant_images.insert(id.to_string(), json!(media.images[&id]));
        variant_videos.insert(
            id.to_string(),
            json!(media.videos.get(&id).map(Vec::as_slice).unwrap_or_default()),
        );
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

    if let Value::Object(prices) = prices::product_prices_for(data, &context) {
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
    let attributes = super_attributes_of(product).await?;
    let variants = Loader::new().load_many(allowed_products).await?;
    Ok(loaded_options(&attributes, &variants.iter().collect::<Vec<_>>()))
}

fn loaded_options(attributes: &[Attribute], variants: &[&ProductData]) -> (AttributeOptionsData, Map<String, Value>) {
    let mut options = AttributeOptionsData::new();
    let mut index = Map::new();
    for data in variants {
        let variant = &data.product;
        for attribute in attributes {
            let value = data
                .attribute_values
                .iter()
                .find(|row| row.attribute_id == attribute.id)
                .and_then(|row| crate::product::data::column_value(row, attribute.column_name()).as_u64())
                .and_then(|id| u32::try_from(id).ok());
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

    (options, index)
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

    let super_attributes = super_attributes_of(product).await?;
    if super_attributes.is_empty() {
        return Ok(attributes);
    }
    let ids: Vec<_> = super_attributes.iter().map(|attribute| attribute.id).collect();
    let mut names: HashMap<_, _> = AttributeTranslation::query()
        .filter(AttributeTranslation::attribute_id.is_in(&ids))
        .filter(AttributeTranslation::locale.eq(locale.as_str()))
        .get()
        .await?
        .into_iter()
        .map(|t| (t.attribute_id, t.name))
        .collect();
    let selected: Vec<_> = options.values().flat_map(|group| group.keys().copied()).collect();
    let models = AttributeOption::query()
        .filter(AttributeOption::id.is_in(&selected))
        .order_by(AttributeOption::id)
        .get()
        .await?;
    let mut by_attribute = HashMap::<_, Vec<_>>::new();
    for option in models {
        by_attribute.entry(option.attribute_id).or_default().push(option);
    }
    let translations: HashMap<_, _> = AttributeOptionTranslation::query()
        .filter(AttributeOptionTranslation::attribute_option_id.is_in(&selected))
        .filter(AttributeOptionTranslation::locale.eq(locale.as_str()))
        .get()
        .await?
        .into_iter()
        .map(|t| (t.attribute_option_id, t))
        .collect();
    for attribute in super_attributes {
        let name = names.remove(&attribute.id).flatten();
        attributes.push(json!({
            "id": attribute.id,
            "code": attribute.code,
            "label": name.filter(|name| !name.is_empty()).unwrap_or_else(|| attribute.admin_name.clone()),
            "swatch_type": attribute.swatch_type,
            "options": attribute_options_data(&attribute, options, with_image_urls, by_attribute.remove(&attribute.id).unwrap_or_default(), &translations).await?,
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
    mut attribute_options: Vec<AttributeOption>,
    translations: &HashMap<u32, AttributeOptionTranslation>,
) -> laravel::Result<Vec<Value>> {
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

        let translation = translations.get(&attribute_option.id);
        let label = translation.and_then(|t| t.label.clone());
        let swatch_alt = translation.and_then(|t| t.swatch_alt.clone());

        let label = label
            .filter(|label| !label.is_empty())
            .or_else(|| attribute_option.admin_name.clone());

        let mut option_data = json!({
            "id": attribute_option.id,
            "label": label,
            "swatch_value": if is_image {
                match attribute_option.swatch_value.as_deref().filter(|path| !path.is_empty()) { Some(path) => json!(laravel::storage::url(path).await?), None => Value::Null }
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
    let media = VariantMedia::load(data).await?;
    display(data, &media).await
}

async fn display(data: &ProductData, media: &VariantMedia) -> laravel::Result<Value> {
    use crate::product::card_family::ListedUnavailableVariant;
    use crate::product::types;
    use std::collections::HashSet;

    let attributes = super_attributes_of(&data.product).await?;
    let context = prices::StorefrontPrices::load().await?;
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
            state["prices"] = prices::product_prices_for(variant, &context);
            state["images"] = json!(media.images[&id]);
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
