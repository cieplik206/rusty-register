use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::model::model;
use serde_json::{Value, json};

use crate::image_cache;
use crate::models::core::Channel;
use crate::models::product::{Product, ProductFlat, ProductImage};
use crate::product::data::ProductData;
use crate::support::{routes, translator};

#[model(table = "product_card_families")]
pub struct ProductCardFamily {
    pub id: u32,
    pub labels: Value,
    #[default]
    pub order_verified: bool,
}

#[model(table = "product_card_family_members")]
pub struct ProductCardFamilyMember {
    pub id: u32,
    pub family_id: u32,
    pub product_id: u32,
    #[default]
    pub position: u32,
    pub labels: Value,
    pub image_path: Option<String>,
    pub sibling_ids: Option<Value>,
}

#[model(table = "product_size_charts")]
pub struct ProductSizeChart {
    pub id: u32,
    pub product_id: u32,
    /// Localized, ordered tables, keyed by locale. Each block contains headers and rows of text cells.
    pub tables: Value,
}

/// Explicitly listed disabled variants may be shown for a stock alert without enabling checkout.
#[model(table = "product_listed_unavailable_variants")]
pub struct ListedUnavailableVariant {
    pub id: u32,
    pub product_id: u32,
}

pub async fn is_listed_variant(data: &ProductData) -> laravel::Result<bool> {
    if data.product.parent_id.is_none() || !data.is_available_in_channel(None) {
        return Ok(false);
    }
    if data.flag("status") {
        return Ok(true);
    }
    ListedUnavailableVariant::query()
        .filter(ListedUnavailableVariant::product_id.eq(data.product.id))
        .exists()
        .await
}

pub async fn size_chart(product_id: u32, locale: &str, fallback: &str) -> laravel::Result<Option<Value>> {
    let Some(chart) = ProductSizeChart::query()
        .filter(ProductSizeChart::product_id.eq(product_id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    Ok([locale, fallback]
        .into_iter()
        .map(|locale| &chart.tables[locale])
        .find(|table| {
            let Some(headers) = table["headers"].as_array() else {
                return false;
            };
            !headers.is_empty()
                && headers.iter().all(Value::is_string)
                && table["rows"].as_array().is_some_and(|rows| {
                    !rows.is_empty()
                        && rows.iter().all(|row| {
                            row.as_array()
                                .is_some_and(|cells| cells.len() == headers.len() && cells.iter().all(Value::is_string))
                        })
                })
        })
        .cloned())
}

pub async fn for_storefront(product: &Product, channel: &Channel) -> laravel::Result<Option<Value>> {
    let Some(current) = ProductCardFamilyMember::query()
        .filter(ProductCardFamilyMember::product_id.eq(product.id))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let family = ProductCardFamily::find_or_fail(current.family_id).await?;
    let mut members = ProductCardFamilyMember::query()
        .filter(ProductCardFamilyMember::family_id.eq(family.id))
        .order_by(ProductCardFamilyMember::position)
        .order_by(ProductCardFamilyMember::product_id)
        .get()
        .await?;
    if !family.order_verified {
        let mut rank = HashMap::from([(product.id, 0)]);
        if let Some(siblings) = current.sibling_ids.as_ref().and_then(Value::as_array) {
            for (position, id) in siblings.iter().enumerate() {
                if let Some(id) = id.as_u64().and_then(|id| u32::try_from(id).ok()) {
                    rank.entry(id).or_insert(position + 1);
                }
            }
        }
        members.sort_by_key(|member| {
            (
                rank.get(&member.product_id).copied().unwrap_or(usize::MAX),
                member.product_id,
            )
        });
    }

    let locale = translator::locale();
    let ids = members.iter().map(|member| member.product_id).collect::<Vec<_>>();
    let flats: HashMap<_, _> = ProductFlat::query()
        .filter(ProductFlat::product_id.is_in(ids.clone()))
        .filter(
            ProductFlat::product_id.is_in(
                db::table("product_channels")
                    .filter(col("channel_id").eq(channel.id))
                    .select(["product_id"]),
            ),
        )
        .filter(ProductFlat::channel.eq(channel.code.as_str()))
        .filter(ProductFlat::locale.eq(locale.as_str()))
        .filter(ProductFlat::status.eq(true))
        .filter(ProductFlat::visible_individually.eq(true))
        .get()
        .await?
        .into_iter()
        .map(|flat| (flat.product_id, flat))
        .collect();
    let mut images = HashMap::new();
    for image in ProductImage::query()
        .filter(ProductImage::product_id.is_in(ids))
        .order_by(ProductImage::position)
        .order_by(ProductImage::id)
        .get()
        .await?
    {
        images.entry(image.product_id).or_insert(image);
    }

    let media = if image_cache::route().is_some() && !images.is_empty() {
        crate::product::media_variants::stored_many(&images.values().collect::<Vec<_>>()).await?
    } else {
        HashMap::new()
    };
    let mut cards = Vec::new();
    for member in members {
        let Some(flat) = flats.get(&member.product_id) else {
            continue;
        };
        let Some(key) = text(flat.url_key.as_deref()) else {
            continue;
        };
        let gallery = match images.get(&member.product_id) {
            Some(im) => crate::product::helpers::product_image::image_urls_with_media(im, media.get(&im.id)).await?,
            None => serde_json::Map::new(),
        };
        let image = match text(member.image_path.as_deref()) {
            Some(path) => image_cache::image_urls(path, Some(image_cache::PRODUCT_IMAGES))
                .await?
                .remove("small_image_url"),
            None => gallery.get("small_image_url").cloned(),
        };
        let preview = gallery
            .get("image_sets")
            .and_then(|sets| sets["gallery"].get("src"))
            .or_else(|| gallery.get("large_image_url"));
        cards.push(json!({
            "id": member.product_id,
            "label": text(member.labels[&locale].as_str()).or(text(flat.name.as_deref())).unwrap_or(&flat.sku),
            "url": routes::url("shop.product_or_category.index", vec![key.into()])?,
            "image": image,
            "preview": preview,
            "current": member.product_id == product.id,
        }));
    }
    Ok((cards.len() > 1 && cards.iter().any(|card| card["current"] == true))
        .then(|| json!({"axis": text(family.labels[&locale].as_str()), "cards": cards})))
}

fn text(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
