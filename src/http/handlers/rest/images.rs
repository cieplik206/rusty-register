//! The images of a card or variant. The checksum of the original file tells one picture from another.
use super::{
    values::{self, refused},
    *,
};
use crate::{
    models::product::Product,
    product::{media_variants, product_media},
    support::{core::media_file_name, storage::default_disk_url},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::{storage, task};
use std::{collections::BTreeMap, io::Cursor};

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_SIDE: u32 = 8192;
const MAX_PIXELS: u64 = 40_000_000;

pub(super) async fn write(ctx: &Context) -> Result<Reply> {
    if ctx.op == Op::AddImage {
        add(ctx).await
    } else {
        arrange(ctx).await
    }
}

/// The images of a product in their order.
pub(super) async fn list(product: u32) -> Result<Vec<Value>> {
    let mut texts: BTreeMap<u32, Value> = BTreeMap::new();
    for row in db::query!(
        "SELECT t.product_image_id,t.locale,t.alt_text FROM product_image_translations t
        JOIN product_images i ON i.id=t.product_image_id WHERE i.product_id={product}"
    )
    .select()
    .await?
    {
        texts
            .entry(row.try_get("product_image_id")?)
            .or_insert_with(|| json!({}))[row.try_get::<String>("locale")?] =
            json!(row.try_get::<Option<String>>("alt_text")?);
    }
    let mut images = Vec::new();
    for row in
        db::query!("SELECT id,path,position,sha256 FROM product_images WHERE product_id={product} ORDER BY position,id")
            .select()
            .await?
    {
        let id: u32 = row.try_get("id")?;
        images.push(json!({"id":format!("img_{id}"),"position":row.try_get::<i32>("position")?,
            "sha256":row.try_get::<Option<String>>("sha256")?,"url":default_disk_url(&row.try_get::<String>("path")?).await?,
            "alt":texts.remove(&id).unwrap_or_else(|| json!({}))}));
    }
    Ok(images)
}

/// A picture the store can show, and the extension of its real format.
fn inspect(bytes: &[u8]) -> Result<&'static str, &'static str> {
    use image::ImageFormat::{Bmp, Jpeg, Png, WebP};
    let (format, extension) = match image::guess_format(bytes) {
        Ok(Jpeg) => (Jpeg, "jpg"),
        Ok(Png) => (Png, "png"),
        Ok(WebP) => (WebP, "webp"),
        Ok(Bmp) => (Bmp, "bmp"),
        _ => return Err("format"),
    };
    let (w, h) = image::ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| "content")?;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err("dimensions");
    }
    image::load_from_memory_with_format(bytes, format)
        .map(|_| extension)
        .map_err(|_| "content")
}

async fn add(ctx: &Context) -> Result<Reply> {
    let product = products::lock(ctx, "shared_product").await?;
    let bad = |reason| refused("invalid_image", "/content_base64".to_owned(), reason);
    let bytes = STANDARD
        .decode(ctx.string("content_base64")?)
        .map_err(|_| bad("base64"))?;
    if bytes.len() > MAX_BYTES {
        return Err(bad("too_large"));
    }
    let digest = hex::encode(Sha256::digest(&bytes));
    if ctx.string("sha256")? != digest {
        return Err(refused("invalid_image", "/sha256".to_owned(), "mismatch"));
    }
    let alt = ctx.body.get("alt");
    let locales = values::locales(ctx)?;
    check_alt(alt, "/alt", &locales)?;
    if let Some(id) = find(product.id, &digest).await? {
        return Ok(ok(reply(ctx, &product, id, false).await?));
    }
    let (bytes, extension) = task::spawn_blocking(move || inspect(&bytes).map(|extension| (bytes, extension)))
        .await?
        .map_err(bad)?;
    let directory = product_media::product_directory(&product);
    let path = media_file_name::resolve(&directory, ctx.body["file_name"].as_str(), extension).await?;
    storage::put(&path, bytes).await?;
    let stored = async {
        let (pid, position) = (product.id, ctx.body["position"].as_i64());
        let last = db::query!("SELECT coalesce(max(position),0)::bigint FROM product_images WHERE product_id={pid}")
            .scalar::<i64>()
            .await?
            .unwrap_or_default();
        let position = position.unwrap_or(last + 1).clamp(1, last + 1);
        db::query!("UPDATE product_images SET position=position+1 WHERE product_id={pid} AND position>={position}")
            .update()
            .await?;
        let id = db::query!(
            "INSERT INTO product_images(type,path,product_id,position,sha256) VALUES('images',{path},{pid},{position},{digest}) RETURNING id"
        )
        .scalar::<u32>()
        .await?
        .ok_or_else(missing)?;
        save_alt(id, alt).await?;
        media_variants::enqueue(id).await?;
        products::settle(&product, false).await?;
        Ok(Reply {
            status: 201,
            ..ok(reply(ctx, &product, id, true).await?)
        })
    }
    .await;
    if stored.is_err() {
        let _ = storage::delete(&path).await;
    }
    stored
}

async fn reply(ctx: &Context, product: &Product, id: u32, created: bool) -> Result<Value> {
    let name = format!("img_{id}");
    let image = list(product.id).await?.into_iter().find(|image| image["id"] == name);
    Ok(json!({"product":products::receipt(ctx, product.id, &[]).await?,"image":image,"created":created}))
}

/// The image of the product with the content. Files stored before checksums were kept get theirs now.
async fn find(product: u32, digest: &str) -> Result<Option<u32>> {
    for row in db::query!("SELECT id,path FROM product_images WHERE product_id={product} AND sha256 IS NULL")
        .select()
        .await?
    {
        let (id, path): (u32, String) = (row.try_get("id")?, row.try_get("path")?);
        if !storage::exists(&path).await? {
            continue;
        }
        let sum = hex::encode(Sha256::digest(storage::get(&path).await?));
        db::query!("UPDATE product_images SET sha256={sum} WHERE id={id}")
            .update()
            .await?;
    }
    db::query!(
        "SELECT id FROM product_images WHERE product_id={product} AND sha256={digest} ORDER BY position,id LIMIT 1"
    )
    .scalar::<u32>()
    .await
}

fn check_alt(alt: Option<&Value>, at: &str, locales: &[String]) -> Result<()> {
    for (locale, text) in alt.and_then(Value::as_object).into_iter().flatten() {
        let pointer = format!("{at}/{locale}");
        if !locales.contains(locale) {
            return Err(refused("invalid_locale", pointer, "unknown"));
        }
        let valid = text.is_null() || text.is_string();
        let text = text.as_str().unwrap_or_default();
        if !valid || text.chars().count() > 255 || text.contains(char::is_control) {
            return Err(refused("invalid_input", pointer, "invalid"));
        }
    }
    Ok(())
}

async fn save_alt(image: u32, alt: Option<&Value>) -> Result<()> {
    for (locale, text) in alt.and_then(Value::as_object).into_iter().flatten() {
        let text = text.as_str();
        db::query!(
            "INSERT INTO product_image_translations(product_image_id,locale,alt_text) VALUES({image},{locale},{text})
            ON CONFLICT(product_image_id,locale) DO UPDATE SET alt_text=excluded.alt_text"
        )
        .statement()
        .await?;
    }
    Ok(())
}

/// The whole list in its new order. What the list leaves out is removed with its files.
async fn arrange(ctx: &Context) -> Result<Reply> {
    let product = products::lock(ctx, "shared_product").await?;
    let pid = product.id;
    let locales = values::locales(ctx)?;
    let mut paths: BTreeMap<u32, String> = BTreeMap::new();
    for row in db::query!("SELECT id,path FROM product_images WHERE product_id={pid} ORDER BY id FOR UPDATE")
        .select()
        .await?
    {
        paths.insert(row.try_get("id")?, row.try_get("path")?);
    }
    for (n, image) in ctx.body["images"].as_array().into_iter().flatten().enumerate() {
        let at = format!("/images/{n}");
        let id = image["id"]
            .as_str()
            .and_then(|s| parse_id(s, "img_").ok())
            .filter(|id| paths.remove(id).is_some())
            .ok_or_else(|| refused("unknown_image", format!("{at}/id"), "unknown"))?;
        check_alt(image.get("alt"), &format!("{at}/alt"), &locales)?;
        let position = n as i32 + 1;
        db::query!("UPDATE product_images SET position={position} WHERE id={id} AND position<>{position}")
            .update()
            .await?;
        save_alt(id, image.get("alt")).await?;
    }
    for (id, path) in paths {
        product_media::delete_after_commit(path).await?;
        media_variants::forget(id).await?;
        db::query!("DELETE FROM product_images WHERE id={id}").delete().await?;
    }
    products::settle(&product, false).await?;
    Ok(ok(
        json!({"product":products::receipt(ctx, pid, &[]).await?,"images":list(pid).await?}),
    ))
}
