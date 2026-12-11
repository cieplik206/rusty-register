//! Port of `packages/Webkul/Attribute/src/Repositories/AttributeOptionRepository.php`.

use laravel::db::{self, Values, col};
use laravel::http::client::Attachment;
use laravel::storage;

use serde_json::Value;

use crate::image_cache;
use crate::models::attribute::AttributeOption;
use crate::support::core;
use crate::support::core::config::display;
use crate::support::core::media_file_name;
use crate::support::core::repositories::fill;

/// `AttributeOptionRepository::SWATCH_DIRECTORY`: the directory the swatch images are stored in.
pub const SWATCH_DIRECTORY: &str = "attribute-options";

/// An option's `swatch_value` as the form gives it: a colour or text value, or an uploaded image
/// (the handler hands the request's `UploadedFile` over as an `Attachment`).
pub enum SwatchValue {
    Value(String),
    Upload(Attachment),
}

/// The `$data` array the repository takes: the option's columns, plus the swatch upload, the name
/// it is stored or renamed under and its alt text. `None` is a key the array does not hold.
#[derive(Default)]
pub struct AttributeOptionData {
    pub attribute_id: Option<u32>,
    pub admin_name: Option<String>,
    pub sort_order: Option<i32>,
    pub swatch_value: Option<SwatchValue>,
    pub swatch_file_name: Option<String>,
    pub swatch_alt: Option<String>,
}

impl AttributeOptionData {
    /// The data of an option's inputs from the attribute form (`options[$key]`), for the attribute
    /// when one is given. An uploaded swatch is handed over by the caller.
    pub fn from_inputs(attribute_id: Option<u32>, inputs: &Value) -> Self {
        let text = |key: &str| inputs.get(key).filter(|value| !value.is_null()).map(display);
        let present = |key: &str| inputs.get(key).map(display);

        Self {
            attribute_id,
            admin_name: text("admin_name"),
            sort_order: text("sort_order").and_then(|order| order.trim().parse().ok()),
            swatch_value: text("swatch_value").map(SwatchValue::Value),
            swatch_file_name: present("swatch_file_name"),
            swatch_alt: present("swatch_alt"),
        }
    }
}

/// Port of `AttributeOptionRepository::create`: creates an option, with its swatch image and alt
/// text.
pub async fn create(data: AttributeOptionData) -> laravel::Result<AttributeOption> {
    create_translated(data, &Value::Null).await
}

/// `create` of an option whose data also carries its translated attributes (`label`), as
/// `Translatable::fill` reads them: under each locale's code, or by name for the current locale.
pub async fn create_translated(data: AttributeOptionData, translations: &Value) -> laravel::Result<AttributeOption> {
    let id = db::table("attribute_options")
        .insert_get_id(columns(&data), "id")
        .await?;
    let id = u32::try_from(id).unwrap_or_default();

    save_translations(translations, id).await?;

    upload_swatch_image(&data, id).await?;
    save_swatch_alt_text(&data, id).await?;

    AttributeOption::find_or_fail(id).await
}

/// Port of `AttributeOptionRepository::update`: updates an option, with its swatch image and alt
/// text.
pub async fn update(data: AttributeOptionData, id: u32) -> laravel::Result<AttributeOption> {
    update_translated(data, &Value::Null, id).await
}

/// `update` of an option whose data also carries its translated attributes.
pub async fn update_translated(
    data: AttributeOptionData,
    translations: &Value,
    id: u32,
) -> laravel::Result<AttributeOption> {
    AttributeOption::find_or_fail(id).await?;

    let fills_any = data.attribute_id.is_some()
        || data.admin_name.is_some()
        || data.sort_order.is_some()
        || matches!(data.swatch_value, Some(SwatchValue::Value(_)));

    if fills_any {
        db::table("attribute_options")
            .filter(col("id").eq(id))
            .update(columns(&data))
            .await?;
    }

    save_translations(translations, id).await?;

    // Prettus returns the option as its columns were saved, before the swatch is renamed.
    let option = AttributeOption::find_or_fail(id).await?;

    upload_swatch_image(&data, id).await?;
    save_swatch_alt_text(&data, id).await?;

    Ok(option)
}

/// Port of Prettus' `delete($id)` for an option, with its translations.
pub async fn delete(id: u32) -> laravel::Result<()> {
    AttributeOption::find_or_fail(id).await?.delete().await
}

/// `Translatable::fill` and `saveTranslations` of the option's `label`.
async fn save_translations(translations: &Value, option_id: u32) -> laravel::Result<()> {
    fill::fill_translations(
        "attribute_option_translations",
        "attribute_option_id",
        u64::from(option_id),
        translations,
        &["label"],
        false,
    )
    .await
}

/// The data's `AttributeOption::$fillable` columns.
fn columns(data: &AttributeOptionData) -> Values {
    let mut values = Values::new();

    if let Some(attribute_id) = data.attribute_id {
        values = values.set("attribute_id", attribute_id);
    }

    if let Some(admin_name) = &data.admin_name {
        values = values.set("admin_name", admin_name.clone());
    }

    if let Some(sort_order) = data.sort_order {
        values = values.set("sort_order", sort_order);
    }

    if let Some(SwatchValue::Value(swatch_value)) = &data.swatch_value {
        values = values.set("swatch_value", swatch_value.clone());
    }

    values
}

/// `AttributeOptionRepository::uploadSwatchImage`: stores an uploaded swatch image, else renames
/// the one already stored.
async fn upload_swatch_image(data: &AttributeOptionData, option_id: u32) -> laravel::Result<()> {
    if let Some(SwatchValue::Upload(file)) = &data.swatch_value {
        let contents = file.read(&laravel::config().app.base_path).await?;

        let encoded = image_cache::to_webp(&contents)?;

        let path = media_file_name::resolve(SWATCH_DIRECTORY, data.swatch_file_name.as_deref(), "webp").await?;

        storage::put(&path, encoded).await?;
        crate::image_cache::controller::prepare(&path).await?;

        db::table("attribute_options")
            .filter(col("id").eq(option_id))
            .update(Values::new().set("swatch_value", path))
            .await?;

        return Ok(());
    }

    rename_swatch_image(data, option_id).await
}

/// `AttributeOptionRepository::saveSwatchAltText`: the swatch's alt text in every requested locale.
async fn save_swatch_alt_text(data: &AttributeOptionData, option_id: u32) -> laravel::Result<()> {
    let Some(swatch_alt) = &data.swatch_alt else {
        return Ok(());
    };

    if AttributeOption::find(option_id).await?.is_none() {
        return Ok(());
    }

    for locale in core::load().await?.requested_locale_codes() {
        let existing: Option<u32> = db::table("attribute_option_translations")
            .filter(col("attribute_option_id").eq(option_id))
            .filter(col("locale").eq(locale.as_str()))
            .value("id")
            .await?;

        match existing {
            Some(id) => {
                db::table("attribute_option_translations")
                    .filter(col("id").eq(id))
                    .update(Values::new().set("swatch_alt", swatch_alt.clone()))
                    .await?;
            }
            None => {
                db::table("attribute_option_translations")
                    .insert(vec![
                        Values::new()
                            .set("attribute_option_id", option_id)
                            .set("locale", locale)
                            .set("swatch_alt", swatch_alt.clone()),
                    ])
                    .await?;
            }
        }
    }

    Ok(())
}

/// `AttributeOptionRepository::renameSwatchImage`: renames a swatch image stored in the swatch
/// directory; colour and text swatches hold a value rather than a path.
async fn rename_swatch_image(data: &AttributeOptionData, option_id: u32) -> laravel::Result<()> {
    let Some(file_name) = &data.swatch_file_name else {
        return Ok(());
    };

    let Some(option) = AttributeOption::find(option_id).await? else {
        return Ok(());
    };

    let swatch_value = option.swatch_value.unwrap_or_default();

    if !swatch_value.starts_with(&format!("{SWATCH_DIRECTORY}/")) {
        return Ok(());
    }

    let renamed = media_file_name::rename_image(&swatch_value, Some(file_name)).await?;

    if renamed != swatch_value {
        db::table("attribute_options")
            .filter(col("id").eq(option_id))
            .update(Values::new().set("swatch_value", renamed))
            .await?;
    }

    Ok(())
}
