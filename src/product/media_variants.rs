//! Named, theme-specific recipes over the existing product image catalogue.
//! Only the upload worker and the backfill command call the image processor.
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use laravel::db::col;
use laravel::queue::{Queueable, job};
use laravel::{db, queue, storage};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use spatie_medialibrary::{Conversion, DefaultPathGenerator, Fit, Media, MediaLibrary, ModelRef, OutputFormat};

use crate::support::core::config;

const OWNER: &str = "rusty-register.product-image";
const COLLECTION: &str = "catalog";
const DEFAULTS: &str = include_str!("../../resources/data/config/product-media.json");

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    fit: Resize,
    box_ratio: [u32; 2],
    widths: Vec<u32>,
    quality: u8,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Resize {
    Crop,
    Contain,
}

#[derive(Clone, Debug)]
struct Variant {
    name: String,
    width: u32,
    height: u32,
    crop: bool,
    quality: u8,
}

fn library() -> MediaLibrary {
    let mut library = MediaLibrary::new();
    library.path_generator(DefaultPathGenerator {
        prefix: "catalog-media".into(),
    });
    library
}

fn owner(id: u32) -> ModelRef {
    ModelRef::new(OWNER, i64::from(id))
}

fn recipes(theme: &str) -> laravel::Result<BTreeMap<String, Recipe>> {
    let mut defaults: BTreeMap<String, Recipe> = serde_json::from_str(DEFAULTS)?;
    for (key, roles) in [
        ("product-media".to_owned(), None),
        (format!("themes.shop.{theme}.customize.media.recipes"), None),
        ("themes.admin_media.recipes".to_owned(), Some("admin_thumb")),
    ] {
        if let Some(overrides) = config::get(&key) {
            for (role, recipe) in serde_json::from_value::<BTreeMap<String, Recipe>>(overrides.clone())? {
                if roles.is_none_or(|allowed| allowed == role)
                    && (key == "product-media" || role != "admin_thumb" || roles.is_some())
                {
                    defaults.insert(role, recipe);
                }
            }
        }
    }
    Ok(defaults)
}

impl Recipe {
    fn variants(&self, source: [u32; 2]) -> laravel::Result<Vec<Variant>> {
        let [a, b] = self.box_ratio;
        if a == 0
            || b == 0
            || a > 8192
            || b > 8192
            || self.widths.is_empty()
            || self.widths.len() > 16
            || !(1..=100).contains(&self.quality)
        {
            return Err(laravel::Error::msg("Invalid product image recipe"));
        }
        let [sw, sh] = source;
        let mut variants = Vec::new();
        for &w in &self.widths {
            if w == 0 || w > 8192 {
                return Err(laravel::Error::msg("Invalid product image width"));
            }
            let h = ((w as f64 * b as f64 / a as f64).round() as u32).max(1);
            if h > 8192 {
                return Err(laravel::Error::msg("Invalid product image height"));
            }
            let crop = matches!(self.fit, Resize::Crop);
            let scale = if crop {
                (sw as f64 / w as f64).min(sh as f64 / h as f64).min(1.0)
            } else {
                (w as f64 / sw as f64).min(h as f64 / sh as f64).min(1.0)
            };
            let (base_w, base_h) = if crop { (w, h) } else { (sw, sh) };
            let width = ((base_w as f64 * scale).round() as u32).max(1);
            let height = ((base_h as f64 * scale).round() as u32).max(1);
            let mode = if crop { "crop" } else { "contain" };
            let name = format!("v1-{mode}-{width}x{height}-q{}", self.quality);
            if !variants.iter().any(|v: &Variant| v.name == name) {
                variants.push(Variant {
                    name,
                    width,
                    height,
                    crop,
                    quality: self.quality,
                });
            }
        }
        variants.sort_by_key(|v| v.width);
        Ok(variants)
    }
}

fn configured_variants(size: [u32; 2]) -> laravel::Result<Vec<Variant>> {
    let mut themes = BTreeSet::from(["default".to_owned()]);
    if let Some(configured) = config::get("themes.shop").and_then(Value::as_object) {
        themes.extend(configured.keys().cloned());
    }
    let mut variants = BTreeMap::new();
    for theme in themes {
        for recipe in recipes(&theme)?.values() {
            for variant in recipe.variants(size)? {
                variants.entry(variant.name.clone()).or_insert(variant);
            }
        }
    }
    Ok(variants.into_values().collect())
}

pub fn dimensions(bytes: &[u8]) -> laravel::Result<[u32; 2]> {
    let (w, h) = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .into_dimensions()
        .map_err(|e| laravel::Error::msg(format!("Invalid product image: {e}")))?;
    if w == 0 || h == 0 {
        return Err(laravel::Error::msg("Empty product image"));
    }
    Ok([w, h])
}

#[derive(Queueable)]
pub struct GenerateProductImages {
    pub image_id: u32,
}

#[job(name = "rusty-register.product-images", tries = 3)]
impl GenerateProductImages {
    async fn handle(self) -> laravel::Result<()> {
        generate(self.image_id).await?;
        if let Some(image) = crate::models::product::ProductImage::find(self.image_id).await?
            && let Some(product) = crate::models::product::Product::find(image.product_id).await?
        {
            crate::fpc::listeners::product::after_update(&product).await?;
        }
        Ok(())
    }
}

pub async fn enqueue(image_id: u32) -> laravel::Result<()> {
    db::after_commit(move || async move {
        queue::dispatch(GenerateProductImages { image_id })
            .on_queue("media")
            .await?;
        Ok(())
    })
    .await
}

pub async fn forget(id: u32) -> laravel::Result<()> {
    library().clear_media_collection(&owner(id), COLLECTION).await?;
    Ok(())
}

async fn locked_source(id: u32) -> laravel::Result<Option<String>> {
    db::table("product_images")
        .filter(col("id").eq(id))
        .lock_for_update()
        .value("path")
        .await
}

pub async fn generate(id: u32) -> laravel::Result<()> {
    let source = db::transaction(async |_| {
        let Some(path) = locked_source(id).await? else {
            return Ok(None);
        };
        let bytes = storage::get(&path).await?;
        let size = dimensions(&bytes)?;
        let variants = configured_variants(size)?;
        let digest = hex::encode(Sha256::digest(&bytes));
        let library = library();
        let owner = owner(id);
        let previous = library.get_first_media(&owner, COLLECTION).await?;
        let mut media = match previous {
            Some(media) if media.custom_properties["sha256"].as_str() == Some(&digest) => {
                let disk = storage::disk(&media.disk)?;
                if !disk.exists(&media.original_path).await? {
                    disk.put(&media.original_path, bytes).await?;
                }
                media
            }
            previous => {
                let name = path.rsplit('/').next().unwrap_or(&path);
                let media = library
                    .add_media_from_bytes(&owner, name, bytes)
                    .with_custom_properties(json!({"sha256":digest,"size":size,"path":path}))
                    .to_media_collection(COLLECTION, Some(&laravel::config().filesystems.default))
                    .await?;
                if let Some(old) = previous {
                    library.delete_media(old.id).await?;
                }
                media
            }
        };
        if media.custom_properties["path"].as_str() != Some(&path) {
            media.set_custom_property("path", json!(path))?;
            library.save(&mut media).await?;
        }
        Ok(Some((path, media, variants)))
    })
    .await?;
    let Some((path, media, variants)) = source else {
        return Ok(());
    };
    let disk = storage::disk(&media.conversions_disk)?;
    for v in variants {
        if let Some(file) = media.generated_conversions.get(&v.name)
            && disk.exists(file).await?
        {
            continue;
        }
        // Commit each file independently. A later encoder failure can be retried without
        // regenerating successful outputs; a concurrent replacement owns its own media ID.
        db::transaction(async |_| {
            if locked_source(id).await?.as_deref() != Some(&path) {
                return Ok(());
            }
            let Some(current) = stored(id, &path).await? else {
                return Ok(());
            };
            if current.id != media.id {
                return Ok(());
            }
            if let Some(file) = current.generated_conversions.get(&v.name)
                && disk.exists(file).await?
            {
                return Ok(());
            }
            let fit = if v.crop { Fit::Crop } else { Fit::Stretch };
            let conversion = Conversion::new(&v.name)
                .fit(fit, v.width, v.height)
                .format(OutputFormat::Webp)
                .quality(v.quality);
            let library = library();
            library.perform_conversion(media.id, &conversion).await?;
            if !library.find(media.id).await?.has_generated_conversion(&v.name) {
                return Err(laravel::Error::msg("Spatie did not produce the requested image"));
            }
            Ok(())
        })
        .await?;
    }
    // A replacement may have retired this source while the job was converting.
    db::transaction(async |_| {
        if locked_source(id).await?.as_deref() == Some(&path) {
            crate::image_cache::controller::prepare(&path).await?;
        }
        Ok(())
    })
    .await
}

pub async fn stored(id: u32, path: &str) -> laravel::Result<Option<Media>> {
    Ok(library()
        .get_first_media(&owner(id), COLLECTION)
        .await?
        .filter(|m| m.custom_properties["path"].as_str() == Some(path)))
}

pub(crate) async fn stored_many(
    images: &[&crate::models::product::ProductImage],
) -> laravel::Result<std::collections::HashMap<u32, Media>> {
    let owners: Vec<_> = images.iter().map(|image| owner(image.id)).collect();
    let groups = library().get_media_for_owners(&owners, COLLECTION).await?;
    Ok(images
        .iter()
        .zip(groups)
        .filter_map(|(image, group)| {
            let media = group.into_iter().next()?;
            (media.custom_properties["path"].as_str() == Some(image.path.as_str())).then_some((image.id, media))
        })
        .collect())
}

/// A stored thumbnail when the worker is done, or the existing original during backfill.
pub async fn admin_preview_url(id: u32, path: &str) -> laravel::Result<String> {
    if let Some(media) = stored(id, path).await? {
        let sets = sets(&media, "default").await?;
        if let Some(url) = sets["admin_thumb"]["src"].as_str() {
            return Ok(url.to_owned());
        }
    }
    Ok(crate::support::storage::url(path))
}

pub async fn sets(media: &Media, theme: &str) -> laravel::Result<Value> {
    let size = serde_json::from_value(media.custom_properties["size"].clone())?;
    let disk = storage::disk(&media.conversions_disk)?;
    let mut sets = serde_json::Map::new();
    for (role, recipe) in recipes(theme)? {
        let mut candidates = Vec::new();
        for v in recipe.variants(size)? {
            if let Some(path) = media.generated_conversions.get(&v.name) {
                let url = disk.url(path).await?;
                candidates.push((url, v.width, v.height));
            }
        }
        if let Some((src, width, height)) = candidates.first() {
            let srcset = candidates
                .iter()
                .map(|(url, w, _)| format!("{url} {w}w"))
                .collect::<Vec<_>>()
                .join(", ");
            if role == "gallery"
                && let Some((url, width, height)) = candidates.last()
            {
                sets.insert(
                    "social".into(),
                    json!({"src":url,"width":width,"height":height,"ready":true}),
                );
            }
            sets.insert(
                role,
                json!({"src":src,"width":width,"height":height,"srcset":srcset,"ready":true}),
            );
        }
    }
    Ok(Value::Object(sets))
}

#[laravel::console::command("media:convert")]
async fn backfill(
    #[arg(long, default_value_t = 0)] after: u32,
    #[arg(long)] limit: Option<u32>,
    console: &mut laravel::console::Console,
) -> laravel::Result<()> {
    let mut cursor = after;
    let mut total = 0;
    while limit.is_none_or(|n| total < n) {
        let batch = limit.map_or(64, |n| (n - total).min(64));
        let ids = db::table("product_images")
            .filter(col("id").gt(cursor))
            .order_by("id")
            .limit(u64::from(batch))
            .pluck::<u32>("id")
            .await?;
        if ids.is_empty() {
            break;
        }
        for id in ids {
            generate(id)
                .await
                .map_err(|e| laravel::Error::msg(format!("Image {id}, resume with --after {cursor}: {e}")))?;
            cursor = id;
            total += 1;
        }
        console.info(format!("Checked {total} product images, last ID {cursor}"));
    }
    if total > 0 {
        crate::fpc::clear().await?;
    }
    Ok(())
}

pub fn source_extension(bytes: &[u8]) -> laravel::Result<&'static str> {
    dimensions(bytes)?;
    match image::guess_format(bytes).ok() {
        Some(image::ImageFormat::Jpeg) => Ok("jpg"),
        Some(image::ImageFormat::Png) => Ok("png"),
        Some(image::ImageFormat::WebP) => Ok("webp"),
        Some(image::ImageFormat::Gif) => Ok("gif"),
        Some(image::ImageFormat::Bmp) => Ok("bmp"),
        Some(image::ImageFormat::Avif) => Ok("avif"),
        _ => Err(laravel::Error::msg("Unsupported product image format")),
    }
}
