//! Port of `packages/Webkul/Product/src/Helpers/ProductImage.php` (the `product_image()` helper).

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::image_cache;
use crate::models::product::{Product, ProductImage, ProductImageTranslation, ProductVideo};
use crate::support::core::config;
use crate::support::{theme, translator};

/// `TemplateRegistry::PRODUCT_IMAGES`.
const PRODUCT_IMAGES: &str = image_cache::PRODUCT_IMAGES;

/// `ImageUrlBuilder::CORE_TEMPLATES`.
const CORE_TEMPLATES: [&str; 3] = ["small", "medium", "large"];

/// `product_image()->getGalleryImages($product)`: the cached urls and alt text of each of the
/// product's stored images, the placeholders of a product of its own without images or videos,
/// else its parent's gallery.
pub async fn get_gallery_images(product: Option<&Product>) -> laravel::Result<Vec<Map<String, Value>>> {
    let Some(product) = product else {
        return Ok(Vec::new());
    };

    let mut images = Vec::new();

    let pictures = images_of(product).await?;
    let details = ImageDetails::load(&pictures.iter().collect::<Vec<_>>()).await?;
    let mut name = None;
    for image in &pictures {
        if !laravel::storage::exists(&image.path).await? {
            continue;
        }
        let alt = match details.alt(image) {
            Some(alt) => alt,
            None => {
                if name.is_none() {
                    name = Some(product_name(product).await?);
                }
                numbered_alt(name.as_deref().unwrap_or_default(), images.len())
            }
        };
        images.push(details.urls_with_alt(image, alt).await?);
    }

    if product.parent_id.is_none() && images.is_empty() {
        let videos = ProductVideo::query()
            .filter(ProductVideo::product_id.eq(product.id))
            .count()
            .await?;
        if videos == 0 {
            images.push(fallback_image_urls(&product_name(product).await?).await?);
        }
    }

    if images.is_empty() {
        let parent = match product.parent_id {
            Some(parent_id) => Product::find(parent_id).await?,
            None => None,
        };
        return Box::pin(get_gallery_images(parent.as_ref())).await;
    }

    Ok(images)
}

/// `product_image()->getProductBaseImage($product)`: the urls of the product's first image through
/// the core sizes, the templates the current theme lists for product images and the original, with
/// its alt text; the placeholders of each when the product has no image.
pub async fn get_product_base_image(product: &Product) -> laravel::Result<Map<String, Value>> {
    let images = images_of(product).await?;

    match images.first() {
        Some(image) => cached_image_urls(image, resolve_alt_text(image, product, 0).await?).await,
        None => fallback_image_urls(&product_name(product).await?).await,
    }
}

/// The first image and localized alt for each card, with one collection read for Spatie media.
pub async fn card_images(
    products: &[crate::product::data::ProductData],
) -> laravel::Result<HashMap<u32, Map<String, Value>>> {
    if products.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<_> = products.iter().map(|data| data.product.id).collect();
    let images = ProductImage::query()
        .filter(ProductImage::product_id.is_in(&ids))
        .order_by(ProductImage::position)
        .order_by(ProductImage::id)
        .get()
        .await?;
    let mut first = HashMap::new();
    for image in &images {
        first.entry(image.product_id).or_insert(image);
    }
    let selected: Vec<_> = first.values().copied().collect();
    let details = ImageDetails::load(&selected).await?;
    let mut cards = HashMap::new();
    for data in products {
        let id = data.product.id;
        let name = config::display(&data.value("name"));
        let urls = if let Some(image) = first.get(&id) {
            details.urls_with_alt(image, details.alt(image).unwrap_or(name)).await?
        } else {
            fallback_image_urls(&name).await?
        };
        cards.insert(id, urls);
    }
    Ok(cards)
}

struct ImageDetails {
    translations: HashMap<u32, Vec<ProductImageTranslation>>,
    media: HashMap<u32, spatie_medialibrary::Media>,
}

impl ImageDetails {
    async fn load(selected: &[&ProductImage]) -> laravel::Result<Self> {
        let image_ids: Vec<_> = selected.iter().map(|img| img.id).collect();
        let mut translations = HashMap::<_, Vec<_>>::new();
        if !image_ids.is_empty() {
            for t in ProductImageTranslation::query()
                .filter(ProductImageTranslation::product_image_id.is_in(&image_ids))
                .get()
                .await?
            {
                translations.entry(t.product_image_id).or_default().push(t);
            }
        }
        let media = if !selected.is_empty() && image_cache::route().is_some() {
            crate::product::media_variants::stored_many(selected).await?
        } else {
            HashMap::new()
        };
        Ok(Self { translations, media })
    }

    fn alt(&self, image: &ProductImage) -> Option<String> {
        localized_alt(self.translations.get(&image.id).map(Vec::as_slice).unwrap_or_default())
            .filter(|alt| !alt.trim().is_empty())
    }
    async fn urls_with_alt(&self, image: &ProductImage, alt: String) -> laravel::Result<Map<String, Value>> {
        let mut urls = image_urls_with_media(image, self.media.get(&image.id)).await?;
        urls.insert("alt".into(), Value::String(alt));
        Ok(urls)
    }
}

/// Galleries and videos for a configurable product, including inherited galleries for empty sizes.
pub(super) struct VariantMedia {
    pub images: HashMap<u32, Vec<Map<String, Value>>>,
    pub videos: HashMap<u32, Vec<Value>>,
}
impl VariantMedia {
    pub async fn load(data: &crate::product::data::ProductData) -> laravel::Result<Self> {
        let records: HashMap<_, _> = std::iter::once(data)
            .chain(data.variants())
            .map(|d| (d.product.id, d))
            .collect();
        let ids: Vec<_> = records.keys().copied().collect();
        let pictures = ProductImage::query()
            .filter(ProductImage::product_id.is_in(&ids))
            .order_by(ProductImage::position)
            .order_by(ProductImage::id)
            .get()
            .await?;
        let details = ImageDetails::load(&pictures.iter().collect::<Vec<_>>()).await?;
        let mut images = HashMap::<_, Vec<_>>::new();
        for picture in &pictures {
            if !laravel::storage::exists(&picture.path).await? {
                continue;
            }
            let gallery = images.entry(picture.product_id).or_default();
            let name = config::display(&records[&picture.product_id].value("name"));
            let alt = details
                .alt(picture)
                .unwrap_or_else(|| numbered_alt(&name, gallery.len()));
            gallery.push(details.urls_with_alt(picture, alt).await?);
        }
        let mut videos = HashMap::<_, Vec<_>>::new();
        for video in ProductVideo::query()
            .filter(ProductVideo::product_id.is_in(&ids))
            .order_by(ProductVideo::position)
            .get()
            .await?
        {
            let entries = videos.entry(video.product_id).or_default();
            if laravel::storage::exists(&video.path).await? {
                entries.push(
                    serde_json::json!({"type":video.r#type,"video_url":laravel::storage::url(&video.path).await?}),
                );
            }
        }
        let parent = data.product.id;
        let mut fallback = images.get(&parent).cloned().unwrap_or_default();
        if fallback.is_empty() && data.product.parent_id.is_none() && !videos.contains_key(&parent) {
            fallback.push(fallback_image_urls(&config::display(&data.value("name"))).await?);
        }
        for variant in data.variants() {
            images.entry(variant.product.id).or_insert_with(|| fallback.clone());
        }
        Ok(Self { images, videos })
    }
}

/// `product_image()->getPlaceholderUrl($template)`: the placeholder the current theme ships for a
/// template in its own build, else the core placeholder of that size.
pub async fn get_placeholder_url(template: &str) -> laravel::Result<String> {
    let registry = image_cache::registry().await?;

    if let Some(url) = registry.placeholder_url(registry.current_theme().as_deref(), template) {
        return Ok(url);
    }

    if CORE_TEMPLATES.contains(&template) {
        return theme::asset(&format!("images/{template}-product-placeholder.webp"), Some("shop"));
    }

    if template == "original" {
        return theme::asset("images/large-product-placeholder.webp", Some("shop"));
    }

    Box::pin(get_placeholder_url("large")).await
}

/// `$product->images`, in their positions.
async fn images_of(product: &Product) -> laravel::Result<Vec<ProductImage>> {
    ProductImage::query()
        .filter(ProductImage::product_id.eq(product.id))
        .order_by(ProductImage::position)
        .get()
        .await
}

/// `resolveAltText`: the image's alt text, else the product's name, numbered after the first.
async fn resolve_alt_text(image: &ProductImage, product: &Product, index: usize) -> laravel::Result<String> {
    if let Some(alt) = alt_text(image).await?.filter(|alt| !alt.trim().is_empty()) {
        return Ok(alt);
    }

    let name = product_name(product).await?;
    Ok(numbered_alt(&name, index))
}

fn numbered_alt(name: &str, index: usize) -> String {
    if index == 0 {
        name.to_owned()
    } else {
        format!("{name} - {}", index + 1).trim().to_owned()
    }
}

/// `$image->alt_text`: the translation of the current locale, else of the fallback locale.
async fn alt_text(image: &ProductImage) -> laravel::Result<Option<String>> {
    let translations = ProductImageTranslation::query()
        .filter(ProductImageTranslation::product_image_id.eq(image.id))
        .get()
        .await?;

    Ok(localized_alt(&translations))
}

fn localized_alt(translations: &[ProductImageTranslation]) -> Option<String> {
    let of = |locale: String| {
        translations
            .iter()
            .find(|translation| translation.locale == locale)
            .map(|translation| translation.alt_text.clone())
    };

    of(translator::locale())
        .or_else(|| of(translator::fallback_locale()))
        .flatten()
}

/// `(string) $product->name`.
async fn product_name(product: &Product) -> laravel::Result<String> {
    Ok(config::display(&product.attribute_value("name").await?))
}

/// `getCachedImageUrls`: `image_urls($path, PRODUCT_IMAGES) + ['alt' => $altText]`.
async fn cached_image_urls(image: &ProductImage, alt: String) -> laravel::Result<Map<String, Value>> {
    let mut urls = image_urls(image).await?;
    urls.insert("alt".into(), Value::String(alt));
    Ok(urls)
}

pub(crate) async fn image_urls(image: &ProductImage) -> laravel::Result<Map<String, Value>> {
    let media = if image_cache::route().is_some() {
        crate::product::media_variants::stored(image.id, &image.path).await?
    } else {
        None
    };
    image_urls_with_media(image, media.as_ref()).await
}

pub(crate) async fn image_urls_with_media(
    image: &ProductImage,
    media: Option<&spatie_medialibrary::Media>,
) -> laravel::Result<Map<String, Value>> {
    let mut urls = image_cache::image_urls(&image.path, Some(PRODUCT_IMAGES)).await?;
    if image_cache::route().is_none() {
        return Ok(urls);
    }
    let registry = image_cache::registry().await?;
    let theme = registry.current_theme();
    let mut sets = match media {
        Some(media) => crate::product::media_variants::sets(media, theme.as_deref().unwrap_or("default")).await?,
        None => serde_json::json!({}),
    };
    for (name, role) in [("small", "thumb"), ("medium", "tile"), ("large", "gallery")] {
        let built_in = registry
            .find(name, theme.as_deref())
            .and_then(|class| image_cache::controller::product_role(name, &class))
            .is_some();
        if !built_in {
            if let Some(roles) = sets.as_object_mut() {
                roles.remove(role);
            }
            continue;
        }
        if sets[role].is_null() {
            sets[role] = serde_json::json!({"ready":false, "src":get_placeholder_url(name).await?});
        }
        if sets[role]["ready"] == true {
            urls.insert(format!("{name}_image_url"), sets[role]["src"].clone());
        }
    }
    if sets.as_object().is_some_and(|roles| !roles.is_empty()) {
        urls.insert("image_sets".into(), sets);
    }
    Ok(urls)
}

/// `getFallbackImageUrls`: the placeholder of every template product images carry, with the alt
/// text.
async fn fallback_image_urls(alt: &str) -> laravel::Result<Map<String, Value>> {
    let mut urls = Map::new();

    for template in template_names().await? {
        urls.insert(
            format!("{template}_image_url"),
            Value::String(get_placeholder_url(&template).await?),
        );
    }

    urls.entry("alt").or_insert(Value::String(alt.to_owned()));
    Ok(urls)
}

/// `ImageUrlBuilder::templateNames(PRODUCT_IMAGES)`: the core sizes, the templates the current
/// theme lists for product images, and the original.
async fn template_names() -> laravel::Result<Vec<String>> {
    let registry = image_cache::registry().await?;
    let listed = registry.listed(registry.current_theme().as_deref(), PRODUCT_IMAGES);

    let mut names: Vec<String> = Vec::new();
    for name in CORE_TEMPLATES
        .iter()
        .map(|name| (*name).to_owned())
        .chain(listed)
        .chain(std::iter::once("original".to_owned()))
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    Ok(names)
}
