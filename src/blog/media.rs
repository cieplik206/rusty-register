use crate::{admin_ui, http::validation::Mimes, support::storage::default_disk_url};
use laravel::{db, http::UploadedFile, prelude::*, storage};
use serde_json::{Value, json};
use std::io::Cursor;

#[laravel::input]
#[validate(anyone)]
pub struct Upload {
    #[validate(required, Mimes(&["jpg","jpeg","png","webp"]), max_kilobytes(8192))]
    file: UploadedFile,
}

fn variants(bytes: &[u8]) -> laravel::Result<(Vec<u8>, Vec<u8>)> {
    let bad = || laravel::abort(422);
    let format = image::guess_format(bytes).map_err(|_| bad())?;
    if !matches!(
        format,
        image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP
    ) {
        return Err(bad());
    }
    let (w, h) = image::ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| bad())?;
    if w == 0 || h == 0 || w > 8192 || h > 8192 || u64::from(w) * u64::from(h) > 20_000_000 {
        return Err(bad());
    }
    let decoded = image::load_from_memory_with_format(bytes, format).map_err(|_| bad())?;
    let encode = |limit| {
        let mut buf = Cursor::new(Vec::new());
        decoded
            .thumbnail(w.min(limit), h.min(limit))
            .write_to(&mut buf, image::ImageFormat::WebP)?;
        Ok::<_, laravel::Error>(buf.into_inner())
    };
    Ok((encode(1920)?, encode(320)?))
}

pub async fn store(Valid(upload): Valid<Upload>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog.media")?;
    let channel = super::channel()?;
    let name = upload.file.client_name().chars().take(200).collect::<String>();
    let bytes = upload.file.bytes().await?;
    let (full, small) = tokio::task::spawn_blocking(move || variants(&bytes)).await??;
    let key = laravel::str::random(40);
    let path = format!("blog/{key}.webp");
    let thumbnail = format!("blog/{key}-320.webp");
    storage::put(&path, full).await?;
    let result = async {
        storage::put(&thumbnail, small).await?;
        let url = default_disk_url(&path).await?;
        let thumb = default_disk_url(&thumbnail).await?;
        db::query!("INSERT INTO blog_media(channel,name,path,thumbnail) VALUES({channel},{name},{path},{thumbnail})")
            .insert()
            .await?;
        Ok::<_, laravel::Error>(Json(json!({"name":name,"url":url,"thumbnail":thumb})))
    }
    .await;
    if result.is_err() {
        let _ = storage::delete(&path).await;
        let _ = storage::delete(&thumbnail).await;
    }
    result
}

#[laravel::query]
pub struct Search {
    q: Option<String>,
}
pub async fn index(Query(f): Query<Search>) -> laravel::Result<Json<Value>> {
    admin_ui::authorize("blog.media")?;
    let channel = super::channel()?;
    let q = f.q.unwrap_or_default();
    let rows=db::query!("SELECT name,path,thumbnail FROM blog_media WHERE channel={channel} AND name ILIKE '%'||{q}||'%' ORDER BY id DESC LIMIT 100").select().await?;
    let mut images = Vec::new();
    for row in rows {
        let path: String = row.try_get("path")?;
        let thumbnail: String = row.try_get("thumbnail")?;
        images.push(json!({"name":row.try_get::<String>("name")?,"url":default_disk_url(&path).await?,"thumbnail":default_disk_url(&thumbnail).await?}));
    }
    Ok(Json(json!(images)))
}
