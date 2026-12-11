//! Port of the variant handling of `packages/Webkul/Product/src/Type/Configurable.php`.

use laravel::db::{self, Values, col};
use serde_json::{Map, Value, json};

use super::repository::{self, Uploads};
use super::{attribute_values, product_images};
use crate::attribute::attributes::{find_by_code, find_by_codes};
use crate::models::attribute::Attribute;
use crate::models::product::Product;
use crate::support::core;
use crate::support::core::config::display;

/// `Configurable::$fillableVariantAttributeCodes`: the attributes a variant is saved with.
const FILLABLE_VARIANT_ATTRIBUTE_CODES: [&str; 9] = [
    "sku",
    "name",
    "url_key",
    "short_description",
    "description",
    "price",
    "weight",
    "status",
    "tax_category_id",
];

/// `$this->attributeRepository->findWhereIn('code', $this->fillableVariantAttributeCodes)`.
async fn fillable_variant_attributes() -> laravel::Result<Vec<Attribute>> {
    find_by_codes(&FILLABLE_VARIANT_ATTRIBUTE_CODES.map(str::to_owned)).await
}

/// The variant's `channel` and `locale`: the data's, else the default channel and its default
/// locale.
async fn channel_and_locale(data: &Value) -> laravel::Result<(Value, Value)> {
    let core = core::load().await?;
    let default_channel = core.default_channel();

    let channel = match data.get("channel").filter(|channel| !channel.is_null()) {
        Some(channel) => channel.clone(),
        None => json!(default_channel.map(|channel| channel.code.clone())),
    };

    let locale = match data.get("locale").filter(|locale| !locale.is_null()) {
        Some(locale) => locale.clone(),
        None => json!(
            default_channel
                .and_then(|channel| core.channel_default_locale(channel))
                .map(|locale| locale.code.clone())
        ),
    };

    Ok((channel, locale))
}

/// Port of `Configurable::create` past `AbstractType::create`: attaches the super attributes and
/// creates a variant for every permutation of their options.
pub async fn create(product: &Product, data: &Value) -> laravel::Result<()> {
    let Some(super_attributes) = data.get("super_attributes").filter(|value| !value.is_null()) else {
        return Ok(());
    };

    let mut fillable = fillable_variant_attributes().await?;
    let mut options: Vec<(String, Vec<Value>)> = Vec::new();

    for (code, attribute_options) in super_attributes.as_object().cloned().unwrap_or_default() {
        let attribute = find_by_code(&code)
            .await?
            .ok_or_else(|| laravel::Error::msg(format!("There is no [{code}] attribute.")))?;

        options.push((attribute.code.clone(), values_of(&attribute_options)));

        db::table("product_super_attributes")
            .insert(
                Values::new()
                    .set("product_id", product.id)
                    .set("attribute_id", attribute.id),
            )
            .await?;

        fillable.push(attribute);
    }

    let (channel, locale) = channel_and_locale(data).await?;

    for permutation in array_permutation(&options) {
        let mut variant_data = Map::new();
        variant_data.insert("channel".to_owned(), channel.clone());
        variant_data.insert("locale".to_owned(), locale.clone());

        create_variant(product, &permutation, variant_data, &fillable, &[], "").await?;
    }

    Ok(())
}

/// Port of `Configurable::update` past `AbstractType::update`: creates the `variant_*` variants,
/// updates the ones sent by id, and deletes the variants left out.
pub async fn update(product: &Product, data: &Value, uploads: &Uploads) -> laravel::Result<()> {
    let mut fillable = fillable_variant_attributes().await?;

    let mut previous_ids: Vec<u32> = Product::query()
        .filter(Product::parent_id.eq(product.id))
        .order_by(Product::id)
        .get()
        .await?
        .into_iter()
        .map(|variant| variant.id)
        .collect();

    let (channel, locale) = channel_and_locale(data).await?;

    for (variant_id, variant_data) in data["variants"].as_object().cloned().unwrap_or_default() {
        let mut variant_data = variant_data.as_object().cloned().unwrap_or_default();
        variant_data.insert("channel".to_owned(), channel.clone());
        variant_data.insert("locale".to_owned(), locale.clone());

        let prefix = format!("variants.{variant_id}.");

        if variant_id.contains("variant_") {
            let mut super_attributes = Vec::new();

            for super_attribute in super_attributes_of(product).await? {
                super_attributes.push((
                    super_attribute.id.to_string(),
                    variant_data.get(&super_attribute.code).cloned().unwrap_or(Value::Null),
                ));

                fillable.push(super_attribute);
            }

            create_variant(product, &super_attributes, variant_data, &fillable, uploads, &prefix).await?;
        } else {
            let id: u32 = variant_id.trim().parse().map_err(|_| laravel::abort(404))?;

            previous_ids.retain(|previous_id| *previous_id != id);

            variant_data.insert(
                "tax_category_id".to_owned(),
                data.get("tax_category_id").cloned().unwrap_or(Value::Null),
            );

            update_variant(Value::Object(variant_data), id, &fillable, uploads, &prefix).await?;
        }
    }

    for id in previous_ids {
        repository::delete(id).await?;
    }

    Ok(())
}

/// `$product->super_attributes`.
pub async fn super_attributes_of(product: &Product) -> laravel::Result<Vec<Attribute>> {
    Attribute::query()
        .filter(
            Attribute::id.is_in(
                db::table("product_super_attributes")
                    .filter(col("product_id").eq(product.id))
                    .select(["attribute_id"]),
            ),
        )
        .order_by(Attribute::id)
        .get()
        .await
}

/// Port of `Configurable::createVariant`: a simple product under the configurable, named and
/// priced from the defaults the data overrides, with the super attributes' options.
async fn create_variant(
    product: &Product,
    super_attributes: &[(String, Value)],
    data: Map<String, Value>,
    fillable: &[Attribute],
    uploads: &Uploads,
    prefix: &str,
) -> laravel::Result<Product> {
    let option_ids: Vec<String> = super_attributes.iter().map(|(_, option)| display(option)).collect();
    let sku = format!("{}-variant-{}", product.sku, option_ids.join("-"));

    let mut variant_data: Map<String, Value> = json!({
        "sku": sku,
        "name": format!("Variant {}", option_ids.join(" ")),
        "price": 0,
        "weight": 0,
        "status": 1,
        "tax_category_id": null,
        "url_key": sku,
        "short_description": sku,
        "description": sku,
        "inventories": [],
    })
    .as_object()
    .cloned()
    .unwrap_or_default();

    variant_data.extend(data);

    let variant = repository::create_model(&json!({
        "type": "simple",
        "sku": sku,
        "attribute_family_id": product.attribute_family_id,
        "parent_id": product.id,
    }))
    .await?;

    for (code, option) in super_attributes {
        variant_data.insert(code.clone(), option.clone());
    }

    let variant_data = Value::Object(variant_data);

    attribute_values::save_values(&variant_data, &variant, fillable, uploads, prefix).await?;
    repository::save_inventories(&variant_data, &variant).await?;
    product_images::upload(
        &repository::media_data(&variant_data, "images", uploads, prefix),
        &variant,
        "images",
    )
    .await?;

    Ok(variant)
}

/// Port of `Configurable::updateVariant`: the variant's sku, values, inventories and images, in
/// its parent's channels.
async fn update_variant(
    data: Value,
    id: u32,
    fillable: &[Attribute],
    uploads: &Uploads,
    prefix: &str,
) -> laravel::Result<()> {
    let variant = Product::find_or_fail(id).await?;

    repository::update_columns(
        &variant,
        &json!({ "sku": data.get("sku").cloned().unwrap_or(Value::Null) }),
    )
    .await?;

    attribute_values::save_values(&data, &variant, fillable, uploads, prefix).await?;
    repository::save_inventories(&data, &variant).await?;
    product_images::upload(
        &repository::media_data(&data, "images", uploads, prefix),
        &variant,
        "images",
    )
    .await?;

    if let Some(parent_id) = variant.parent_id {
        let channel_ids: Vec<u32> = db::table("product_channels")
            .filter(col("product_id").eq(parent_id))
            .pluck("channel_id")
            .await?;

        repository::sync("product_channels", "product_id", "channel_id", variant.id, &channel_ids).await?;
    }

    Ok(())
}

/// The option ids posted for a super attribute.
fn values_of(options: &Value) -> Vec<Value> {
    match options {
        Value::Array(options) => options.clone(),
        Value::Object(options) => options.values().cloned().collect(),
        _ => Vec::new(),
    }
}

/// Port of the `array_permutation` helper: every combination of one option per attribute, the
/// first options of later attributes varying slowest.
fn array_permutation(input: &[(String, Vec<Value>)]) -> Vec<Vec<(String, Value)>> {
    let mut results: Vec<Vec<(String, Value)>> = Vec::new();

    for (key, values) in input {
        let Some((first, rest)) = values.split_first() else {
            continue;
        };

        if results.is_empty() {
            results = values.iter().map(|value| vec![(key.clone(), value.clone())]).collect();

            continue;
        }

        let mut append = Vec::new();

        for result in &mut results {
            result.push((key.clone(), first.clone()));

            for item in rest {
                let mut copy = result.clone();

                if let Some(last) = copy.last_mut() {
                    last.1 = item.clone();
                }

                append.push(copy);
            }
        }

        results.extend(append);
    }

    results
}
