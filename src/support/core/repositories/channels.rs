//! Port of `Webkul\Core\Repositories\ChannelRepository`.

use laravel::db::{self, Values, col};
use laravel::storage;
use serde_json::{Map, Value};

use super::fill;
use super::{RepositoryEntityCreated, RepositoryEntityUpdated, Upload};
use crate::models::core::Channel;
use crate::support::core::media_file_name;
use crate::support::translator;

/// The PHP class the repository's events and cache are named by.
pub const REPOSITORY: &str = "Webkul\\Core\\Repositories\\ChannelRepository";

/// `Channel::$fillable`, without the attributes its translations hold.
const FILLABLE: [&str; 8] = [
    "code",
    "theme",
    "hostname",
    "default_locale_id",
    "base_currency_id",
    "root_category_id",
    "is_maintenance_on",
    "allowed_ips",
];

/// `Channel::$translatedAttributes`.
const TRANSLATED_ATTRIBUTES: [&str; 5] = ["name", "description", "maintenance_mode_text", "home_seo", "logo_alt"];

/// The images a channel form uploads (`logo[]`, `favicon[]`).
#[derive(Debug, Clone, Default)]
pub struct ChannelImages {
    pub logo: Vec<Upload>,
    pub favicon: Vec<Upload>,
}

/// `ChannelRepository::find($id)`.
pub async fn find(id: u32) -> laravel::Result<Option<Channel>> {
    Channel::find(id).await
}

/// `ChannelRepository::all()`, cached until a write invalidates it.
pub async fn all() -> laravel::Result<Vec<Channel>> {
    super::remember(REPOSITORY, "all", "[\"*\"]", || Channel::query().get()).await
}

/// `ChannelRepository::create($data)`: the channel with its translations, locales, currencies
/// and inventory sources, and the uploaded images, invalidating the cache once the images are
/// written.
pub async fn create(mut data: Value, images: ChannelImages) -> laravel::Result<Channel> {
    let locales = locale_codes().await?;

    if let Some(fields) = data.as_object_mut() {
        for locale in &locales {
            for attribute in TRANSLATED_ATTRIBUTES {
                let Some(value) = fields.get(attribute).filter(|value| !value.is_null()).cloned() else {
                    continue;
                };

                let translation = fields
                    .entry(locale.clone())
                    .or_insert_with(|| Value::Object(Map::new()));

                if let Some(translation) = translation.as_object_mut() {
                    translation.insert(attribute.to_owned(), value);
                }
            }
        }
    }

    let id = db::table("channels")
        .insert_get_id(
            fill::fillable_row("channels", &data, &FILLABLE)
                .await?
                .set("created_at", laravel::now())
                .set("updated_at", laravel::now()),
            "id",
        )
        .await?;
    let id = u64::try_from(id).unwrap_or_default();

    save_translations(&data, id, &locales).await?;

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    sync_relations(&data, id).await?;

    let mut channel = find_or_fail(id).await?;

    upload_images(&data, &mut channel, "logo", &images.logo).await?;
    upload_images(&data, &mut channel, "favicon", &images.favicon).await?;

    RepositoryEntityCreated {
        repository: REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    Ok(channel)
}

/// `ChannelRepository::update($data, $id)`: images the form no longer carries are removed, and the
/// cache is invalidated once they are.
pub async fn update(data: Value, id: u32, images: ChannelImages) -> laravel::Result<Channel> {
    let id = u64::from(id);

    find_or_fail(id).await?;

    db::table("channels")
        .filter(col("id").eq(id))
        .update(
            fill::fillable_row("channels", &data, &FILLABLE)
                .await?
                .set("updated_at", laravel::now()),
        )
        .await?;

    save_translations(&data, id, &locale_codes().await?).await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    sync_relations(&data, id).await?;

    let mut channel = find_or_fail(id).await?;

    upload_images(&data, &mut channel, "logo", &images.logo).await?;
    upload_images(&data, &mut channel, "favicon", &images.favicon).await?;

    RepositoryEntityUpdated {
        repository: REPOSITORY,
        id,
    }
    .dispatch()
    .await?;

    Ok(channel)
}

/// `uploadImages($data, $channel, $type)`: a new upload replaces the stored image, an image the
/// form no longer carries is removed with its alt text, and a kept one may be renamed; the alt
/// text the form gives goes to the requested locales' translations.
async fn upload_images(
    data: &Value,
    channel: &mut Channel,
    image_type: &str,
    uploads: &[Upload],
) -> laravel::Result<()> {
    let meta = first_meta(data.get(format!("{image_type}_meta")));
    let desired_name = meta.get("file_name").and_then(Value::as_str);

    let current = image(channel, image_type);

    if let Some(file) = uploads.first() {
        if let Some(current) = current.as_deref().filter(|current| !current.is_empty()) {
            storage::delete(current).await?;
        }

        let path = media_file_name::resolve(
            &format!("channels/{}", channel.id),
            desired_name,
            &media_file_name::extension(&file.client_name, &file.contents),
        )
        .await?;

        storage::put(&path, file.contents.clone()).await?;

        save_image(channel, image_type, Some(path)).await?;
    } else if data.get(image_type).is_none_or(Value::is_null) {
        if let Some(current) = current.as_deref().filter(|current| !current.is_empty()) {
            storage::delete(current).await?;
        }

        save_image(channel, image_type, None).await?;

        clear_media_alt_text(channel, &format!("{image_type}_alt")).await?;

        return Ok(());
    } else if let Some(current) = current.filter(|current| !current.is_empty()) {
        let renamed = media_file_name::rename(&current, desired_name).await?;

        if renamed != current {
            save_image(channel, image_type, Some(renamed)).await?;
        }
    }

    let alt = format!("{image_type}_alt");

    if let Some(alt_text) = meta.get("alt_text")
        && TRANSLATED_ATTRIBUTES.contains(&alt.as_str())
    {
        let core = crate::support::core::load().await?;

        for locale in core.requested_locale_codes() {
            db::table("channel_translations")
                .filter(col("channel_id").eq(channel.id))
                .filter(col("locale").eq(locale.as_str()))
                .update(fill::set(Values::new(), &alt, alt_text).set("updated_at", laravel::now()))
                .await?;
        }
    }

    Ok(())
}

/// `clearMediaAltText($channel, $attribute)`: every translation loses the image's alt text.
async fn clear_media_alt_text(channel: &Channel, attribute: &str) -> laravel::Result<()> {
    if !TRANSLATED_ATTRIBUTES.contains(&attribute) {
        return Ok(());
    }

    db::table("channel_translations")
        .filter(col("channel_id").eq(channel.id))
        .update(
            Values::new()
                .set(attribute, None::<String>)
                .set("updated_at", laravel::now()),
        )
        .await?;

    Ok(())
}

/// `$channel->{$type} = $path; $channel->save()`.
async fn save_image(channel: &mut Channel, image_type: &str, path: Option<String>) -> laravel::Result<()> {
    db::table("channels")
        .filter(col("id").eq(channel.id))
        .update(
            Values::new()
                .set(image_type, path.clone())
                .set("updated_at", laravel::now()),
        )
        .await?;

    match image_type {
        "favicon" => channel.favicon = path,
        _ => channel.logo = path,
    }

    Ok(())
}

fn image(channel: &Channel, image_type: &str) -> Option<String> {
    match image_type {
        "favicon" => channel.favicon.clone(),
        _ => channel.logo.clone(),
    }
}

/// `collect($data[$type.'_meta'] ?? [])->first() ?? []`.
fn first_meta(meta: Option<&Value>) -> Map<String, Value> {
    let first = match meta {
        Some(Value::Array(items)) => items.first(),
        Some(Value::Object(items)) => items.values().next(),
        _ => None,
    };

    first.and_then(Value::as_object).cloned().unwrap_or_default()
}

/// The channel's locales, currencies and inventory sources become those the form lists.
async fn sync_relations(data: &Value, id: u64) -> laravel::Result<()> {
    fill::sync("channel_locales", "channel_id", id, "locale_id", &data["locales"]).await?;
    fill::sync(
        "channel_currencies",
        "channel_id",
        id,
        "currency_id",
        &data["currencies"],
    )
    .await?;
    fill::sync(
        "channel_inventory_sources",
        "channel_id",
        id,
        "inventory_source_id",
        &data["inventory_sources"],
    )
    .await
}

async fn save_translations(data: &Value, id: u64, locales: &[String]) -> laravel::Result<()> {
    let translations = fill::translations(data, &TRANSLATED_ATTRIBUTES, locales, &translator::locale());

    fill::save_translations("channel_translations", "channel_id", id, &translations).await
}

/// The codes `Translatable` knows as locales: every locale of the store.
async fn locale_codes() -> laravel::Result<Vec<String>> {
    Ok(super::locales::all()
        .await?
        .into_iter()
        .map(|locale| locale.code)
        .collect())
}

/// `ChannelRepository::delete($id)`.
pub async fn delete(id: u32) -> laravel::Result<()> {
    find_or_fail(u64::from(id)).await?;

    super::delete_row(REPOSITORY, "channels", u64::from(id)).await
}

async fn find_or_fail(id: u64) -> laravel::Result<Channel> {
    Channel::find_or_fail(u32::try_from(id).unwrap_or_default()).await
}
