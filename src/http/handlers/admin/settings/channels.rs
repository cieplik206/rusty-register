//! Port of `Webkul\Admin\Http\Controllers\Settings\ChannelController`.

use std::collections::BTreeMap;

use laravel::db;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use super::{datagrid, request_only};
use crate::admin::data_grids::settings::channels::ChannelDataGrid;
use crate::data_grid::GridRow;
use crate::events::{ChannelCreated, ChannelCreating, ChannelDeleted, ChannelDeleting, ChannelSaved, ChannelUpdating};
use crate::http::input::Submitted;
use crate::http::validation::{Boolean, Mimes};
use crate::models::core::{Channel, Currency};
use crate::models::inventory::InventorySource;
use crate::support::core::config::{self, display};
use crate::support::core::media_file_name;
use crate::support::core::repositories::Upload;
use crate::support::core::repositories::channels::{self, ChannelImages};
use crate::support::core::rules::Code;
use crate::support::translator::{self, trans};
use crate::support::{core, maintenance, routes, storage};

/// Laravel's `in_array:{other}.*`: the value is one of the other field's items, compared
/// loosely.
struct InArray(&'static str);

impl ValidationRule for InArray {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let text = |value: &InputValue| match Submitted::of(value) {
            Submitted::String(text) => Some(text.to_owned()),
            Submitted::Number(number) => Some(number.to_string()),
            Submitted::Bool(flag) => Some(if flag { "1".to_owned() } else { String::new() }),
            _ => None,
        };

        let value = field.value.and_then(text);
        let items: Vec<String> = match field.input.get(self.0).map(Submitted::of) {
            Some(Submitted::Array(items)) => items.iter().filter_map(text).collect(),
            Some(Submitted::Object(items)) => items.values().filter_map(text).collect(),
            _ => Vec::new(),
        };
        let found = value.is_some_and(|value| items.contains(&value));

        if found {
            Ok(())
        } else {
            Err(field.reject(trans("validation.in_array", &[("other", &format!("{}.*", self.0))])))
        }
    }
}

/// `logo_meta.*`: the alt text and file name the media drawer sends for the logo.
#[laravel::input]
pub struct LogoMeta {
    #[validate(max_length(255))]
    alt_text: Option<String>,
    #[validate(max_length(150))]
    file_name: Option<String>,
}

/// `favicon_meta.*`: the file name the media drawer sends for the favicon.
#[laravel::input]
pub struct FaviconMeta {
    #[validate(max_length(150))]
    file_name: Option<String>,
}

/// The rules `store` and `update` share.
fn image_rules(rules: Rules, form: &str) -> Rules {
    rules
        .each_value("logo", [Rule::custom(Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]))])
        .keyed("logo")
        .nullable_items("logo")
        .item_label("logo", trans(&format!("admin::app.settings.channels.{form}.logo"), &[]))
        .each_value(
            "favicon",
            [Rule::custom(Mimes(&["bmp", "jpeg", "jpg", "png", "webp", "ico"]))],
        )
        .keyed("favicon")
        .nullable_items("favicon")
        .item_label(
            "favicon",
            trans(&format!("admin::app.settings.channels.{form}.favicon"), &[]),
        )
}

/// The store action's rules.
#[laravel::input]
pub struct StoreChannel {
    #[validate(required, max_length(255), unique("channels", "code"), Code)]
    code: Option<String>,
    #[validate(required, max_length(255))]
    name: Option<String>,
    description: Option<String>,
    #[validate(required, min_items(1))]
    inventory_sources: Option<Vec<Value>>,
    #[validate(required)]
    root_category_id: Option<Value>,
    #[validate(unique("channels", "hostname"), max_length(255))]
    hostname: Option<String>,
    #[validate(required, min_items(1))]
    locales: Option<Vec<Value>>,
    #[validate(required, InArray("locales"))]
    default_locale_id: Option<Value>,
    #[validate(required, min_items(1))]
    currencies: Option<Vec<Value>>,
    #[validate(required, InArray("currencies"))]
    base_currency_id: Option<Value>,
    theme: Option<Value>,
    #[validate(each)]
    logo_meta: Option<BTreeMap<String, LogoMeta>>,
    #[validate(each)]
    favicon_meta: Option<BTreeMap<String, FaviconMeta>>,
    #[validate(required)]
    seo_title: Option<String>,
    #[validate(required)]
    seo_description: Option<String>,
    #[validate(required)]
    seo_keywords: Option<String>,
    #[validate(Boolean)]
    is_maintenance_on: Option<Value>,
    maintenance_mode_text: Option<Value>,
    allowed_ips: Option<Value>,
}

impl ValidatesRequest for StoreChannel {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(image_rules(rules, "create"))
    }
}

/// The update action's rules; the translated fields come under the requested locale's code.
#[laravel::input]
pub struct UpdateChannel {
    #[validate(required, max_length(255), Code)]
    code: Option<String>,
    #[validate(required, min_items(1))]
    inventory_sources: Option<Vec<Value>>,
    #[validate(required)]
    root_category_id: Option<Value>,
    #[validate(max_length(255))]
    hostname: Option<String>,
    #[validate(required, min_items(1))]
    locales: Option<Vec<Value>>,
    #[validate(required, InArray("locales"))]
    default_locale_id: Option<Value>,
    #[validate(required, min_items(1))]
    currencies: Option<Vec<Value>>,
    #[validate(required, InArray("currencies"))]
    base_currency_id: Option<Value>,
    theme: Option<Value>,
    #[validate(each)]
    logo_meta: Option<BTreeMap<String, LogoMeta>>,
    #[validate(each)]
    favicon_meta: Option<BTreeMap<String, FaviconMeta>>,
    #[validate(Boolean)]
    is_maintenance_on: Option<Value>,
    allowed_ips: Option<Value>,
}

impl ValidatesRequest for UpdateChannel {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = request
            .current_route()
            .and_then(|route| route.param("id"))
            .and_then(|id| id.parse::<u32>().ok())
            .unwrap_or_default();
        let locale = core::current().requested_locale_code();

        let rules = rules
            .field("code", [Rule::unique(Channel::code).ignore(id)])
            .field("hostname", [Rule::unique(Channel::hostname).ignore(id)])
            .field(format!("{locale}.name"), (Rule::required(), Rule::max_length(255)))
            .field(format!("{locale}.seo_title"), (Rule::required(), Rule::string()))
            .field(format!("{locale}.seo_description"), (Rule::required(), Rule::string()))
            .field(format!("{locale}.seo_keywords"), (Rule::required(), Rule::string()));

        Ok(image_rules(rules, "edit"))
    }
}

/// `logo[]` as a list of uploads.
#[laravel::input]
#[validate(anyone)]
struct LogoList {
    logo: Option<Vec<Option<UploadedFile>>>,
}

/// `logo[image_0]` as uploads keyed by the media drawer's image ids.
#[laravel::input]
#[validate(anyone)]
struct LogoMap {
    logo: Option<BTreeMap<String, Option<UploadedFile>>>,
}

/// `favicon[]` as a list of uploads.
#[laravel::input]
#[validate(anyone)]
struct FaviconList {
    favicon: Option<Vec<Option<UploadedFile>>>,
}

/// `favicon[image_0]` as uploads keyed by the media drawer's image ids.
#[laravel::input]
#[validate(anyone)]
struct FaviconMap {
    favicon: Option<BTreeMap<String, Option<UploadedFile>>>,
}

async fn to_uploads(files: impl IntoIterator<Item = Option<UploadedFile>>) -> laravel::Result<Vec<Upload>> {
    let mut uploads = Vec::new();

    for file in files.into_iter().flatten() {
        uploads.push(Upload {
            client_name: file.client_name().to_owned(),
            contents: file.bytes().await?,
        });
    }

    Ok(uploads)
}

/// `request()->file('logo')` and `request()->file('favicon')`, sent as lists or keyed by image id.
/// The other entries, such as the empty one that keeps the current image, hold no upload.
async fn channel_images(mut request: Request) -> laravel::Result<ChannelImages> {
    request.transform_input(|input| {
        for image in ["logo", "favicon"] {
            match input.get_mut(image) {
                Some(Value::Object(entries)) => entries.clear(),
                Some(Value::Array(entries)) => entries.clear(),
                Some(_) => {
                    input.remove(image);
                }
                None => {}
            }
        }
    });

    let logo = match request.validate::<LogoMap>().await {
        Ok(LogoMap { logo }) => to_uploads(logo.unwrap_or_default().into_values()).await?,
        Err(_) => to_uploads(request.validate::<LogoList>().await?.logo.unwrap_or_default()).await?,
    };

    let favicon = match request.validate::<FaviconMap>().await {
        Ok(FaviconMap { favicon }) => to_uploads(favicon.unwrap_or_default().into_values()).await?,
        Err(_) => to_uploads(request.validate::<FaviconList>().await?.favicon.unwrap_or_default()).await?,
    };

    Ok(ChannelImages { logo, favicon })
}

/// The fields the store and update rules validate, as `$this->validate()` returns them.
const VALIDATED: [&str; 21] = [
    "code",
    "name",
    "description",
    "inventory_sources",
    "root_category_id",
    "hostname",
    "locales",
    "default_locale_id",
    "currencies",
    "base_currency_id",
    "theme",
    "logo",
    "logo_meta",
    "favicon",
    "favicon_meta",
    "seo_title",
    "seo_description",
    "seo_keywords",
    "is_maintenance_on",
    "maintenance_mode_text",
    "allowed_ips",
];

/// `setSEOContent($data)`: the SEO fields move under `home_seo`.
fn set_seo_content(data: &mut Map<String, Value>) {
    let mut home_seo = Map::new();

    for (field, key) in [
        ("seo_title", "meta_title"),
        ("seo_description", "meta_description"),
        ("seo_keywords", "meta_keywords"),
    ] {
        home_seo.insert(key.to_owned(), data.remove(field).unwrap_or(Value::Null));
    }

    data.insert("home_seo".to_owned(), Value::Object(home_seo));
}

/// Whether the form's maintenance switch is on: a switch left off posts nothing or an empty value.
fn is_switched_on(value: Option<&Value>) -> bool {
    value.is_some_and(|value| display(value) == "1")
}

/// `app()->maintenanceMode()->activate([])` or `deactivate()`, as the channel's switch says.
async fn apply_maintenance_mode(channel: &Channel) -> laravel::Result<()> {
    if channel.is_maintenance_on {
        maintenance::activate(json!([])).await
    } else {
        maintenance::deactivate().await
    }
}

/// `findWhere(['status' => 1])` of the inventory sources and `getRootCategories()`, which the
/// channel forms list.
async fn form_data() -> laravel::Result<Map<String, Value>> {
    let inventory_sources = InventorySource::query()
        .filter(InventorySource::status.eq(true))
        .get()
        .await?;

    let mut data = Map::new();
    data.insert(
        "activeInventorySources".to_owned(),
        serde_json::to_value(inventory_sources)?,
    );
    data.insert("rootCategories".to_owned(), Value::Array(root_categories().await?));

    Ok(data)
}

/// `CategoryRepository::getRootCategories()`: the categories without a parent, each named in
/// the current locale, else the fallback locale.
async fn root_categories() -> laravel::Result<Vec<Value>> {
    let locale = translator::locale();
    let fallback = translator::fallback_locale();
    let mut categories = Vec::new();

    for GridRow(mut category) in db::table("categories")
        .filter(db::col("parent_id").is_null())
        .get::<GridRow>()
        .await?
    {
        let mut name = Value::Null;
        for code in [&locale, &fallback] {
            let translation = db::table("category_translations")
                .filter(db::col("category_id").eq(category.get("id").map(display).unwrap_or_default()))
                .filter(db::col("locale").eq(code.as_str()))
                .first::<GridRow>()
                .await?;

            if let Some(GridRow(translation)) = translation {
                name = translation.get("name").cloned().unwrap_or(Value::Null);
                break;
            }
        }

        category.insert("name".to_owned(), name);
        categories.push(Value::Object(category.into_iter().collect()));
    }

    Ok(categories)
}

/// `admin.settings.channels.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ChannelDataGrid::data_grid()).await;
    }

    Ok(crate::admin_ui::page("admin.settings.channels.index", ()).into_response())
}

/// `admin.settings.channels.create`.
pub async fn create() -> laravel::Result<Response> {
    Ok(crate::admin_ui::page("admin.settings.channels.create", form_data().await?).into_response())
}

/// `admin.settings.channels.store`.
pub async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    request.validate::<StoreChannel>().await?;
    let images = channel_images(request).await?;

    let Value::Object(mut data) = request_only(&VALIDATED) else {
        return Err(laravel::abort(500));
    };
    set_seo_content(&mut data);
    let is_maintenance_on = is_switched_on(data.get("is_maintenance_on"));
    data.insert("is_maintenance_on".to_owned(), json!(is_maintenance_on));

    ChannelCreating.dispatch().await?;

    let channel = channels::create(Value::Object(data), images).await?;

    apply_maintenance_mode(&channel).await?;

    ChannelCreated { channel }.dispatch().await?;

    session.flash(
        "success",
        trans("admin::app.settings.channels.create.create-success", &[]),
    );

    routes::redirect("admin.settings.channels.index")
}

/// `admin.settings.channels.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let channel = Channel::find_or_fail(id).await?;

    let mut attributes = match serde_json::to_value(&channel)? {
        Value::Object(attributes) => attributes,
        _ => Map::new(),
    };

    let translations = channel.translations().get().await?;
    let logo_alt = [translator::locale(), translator::fallback_locale()]
        .iter()
        .find_map(|locale| translations.iter().find(|translation| &translation.locale == locale))
        .and_then(|translation| translation.logo_alt.clone());

    attributes.insert("translations".to_owned(), serde_json::to_value(&translations)?);
    attributes.insert(
        "locales".to_owned(),
        serde_json::to_value(channel.locales().query().get().await?)?,
    );
    attributes.insert(
        "currencies".to_owned(),
        serde_json::to_value(channel.currencies().query().get().await?)?,
    );
    attributes.insert(
        "inventory_sources".to_owned(),
        serde_json::to_value(channel.inventory_sources().query().get().await?)?,
    );
    attributes.insert("logo_alt".to_owned(), json!(logo_alt));

    for (image, path) in [("logo", &channel.logo), ("favicon", &channel.favicon)] {
        let path = path.as_deref().filter(|path| !path.is_empty());

        attributes.insert(format!("{image}_url"), json!(path.map(storage::url)));
        attributes.insert(
            format!("{image}_file_name"),
            json!(media_file_name::file_name(path.unwrap_or_default())),
        );
    }

    let mut data = form_data().await?;
    data.insert("channel".to_owned(), Value::Object(attributes));

    Ok(crate::admin_ui::page("admin.settings.channels.edit", data).into_response())
}

/// `admin.settings.channels.update`: the translated fields come under the requested locale.
pub async fn update(session: Session, Params(id): Params<u32>, request: Request) -> laravel::Result<Redirect> {
    request.validate::<UpdateChannel>().await?;
    let images = channel_images(request).await?;

    let locale = core::current().requested_locale_code();

    let Value::Object(mut data) = request_only(&VALIDATED) else {
        return Err(laravel::abort(500));
    };
    for field in [
        "name",
        "description",
        "seo_title",
        "seo_description",
        "seo_keywords",
        "maintenance_mode_text",
    ] {
        data.remove(field);
    }

    let mut translated: Map<String, Value> = match request_only(&[&locale]).get(&locale) {
        Some(Value::Object(fields)) => fields
            .iter()
            .filter(|(field, _)| {
                [
                    "name",
                    "description",
                    "seo_title",
                    "seo_description",
                    "seo_keywords",
                    "maintenance_mode_text",
                ]
                .contains(&field.as_str())
            })
            .map(|(field, value)| (field.clone(), value.clone()))
            .collect(),
        _ => Map::new(),
    };
    set_seo_content(&mut translated);
    data.insert(locale, Value::Object(translated));

    let is_maintenance_on = is_switched_on(request_only(&["is_maintenance_on"]).get("is_maintenance_on"));
    data.insert("is_maintenance_on".to_owned(), json!(is_maintenance_on));

    ChannelUpdating { id }.dispatch().await?;

    let channel = channels::update(Value::Object(data), id, images).await?;

    apply_maintenance_mode(&channel).await?;

    ChannelSaved {
        channel: channel.clone(),
    }
    .dispatch()
    .await?;

    let base_currency = Currency::find_or_fail(channel.base_currency_id).await?;
    if session.get::<String>("currency").as_deref() != Some(base_currency.code.as_str()) {
        session.put("currency", base_currency.code);
    }

    session.flash(
        "success",
        trans("admin::app.settings.channels.edit.update-success", &[]),
    );

    routes::redirect("admin.settings.channels.index")
}

/// `admin.settings.channels.delete`: the store's default channel is never deleted.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    let channel = Channel::find_or_fail(id).await?;

    if channel.code == config::app_channel() {
        let body = json!({ "message": trans("admin::app.settings.channels.index.last-delete-error", &[]) });

        return Ok((StatusCode::BAD_REQUEST, Json(body)).into_response());
    }

    let deleted = async {
        ChannelDeleting { id }.dispatch().await?;

        channels::delete(id).await?;

        ChannelDeleted { id }.dispatch().await
    };

    match deleted.await {
        Ok(()) => Ok(Json(json!({
            "message": trans("admin::app.settings.channels.index.delete-success", &[]),
        }))
        .into_response()),
        Err(error) => {
            tracing::error!("{error}");
            let body = json!({ "message": trans("admin::app.settings.channels.index.delete-failed", &[]) });

            Ok((StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response())
        }
    }
}
