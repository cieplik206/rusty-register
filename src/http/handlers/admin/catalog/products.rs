//! Port of `Webkul\Admin\Http\Controllers\Catalog\ProductController`, its `ProductForm` and
//! `InventoryRequest`.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::db::{self, col};
use laravel::http::UploadedFile;
use laravel::http::client::Attachment;
use laravel::prelude::*;
use laravel::validation::{Field, InputValue, Rule, RuleError, Rules, ValidatesRequest, ValidationRule};
use serde_json::{Map, Value, json};

use super::{MassDestroyRequest, MassUpdateRequest, product_edit, request_all};
use crate::admin::data_grids::catalog::products::ProductDataGrid;
use crate::admin::validations::{ConfigurableUniqueSku, ProductCategoryUniqueSlug};
use crate::attribute::attributes::configurable_attributes;
use crate::events::{
    ProductCreated, ProductCreating, ProductDeleted, ProductDeleting, ProductUpdated, ProductUpdating,
    ProductsDatagridSync,
};
use crate::http::handlers::admin::settings::datagrid;
use crate::http::input::Submitted;
use crate::http::validation::{MaxText, Mimes, detected_mime_type};
use crate::models::attribute::{Attribute, AttributeFamily};
use crate::models::product::Product;
use crate::product::data::{is_empty, to_number};
use crate::product::search::{SearchEngine, admin_engine};
use crate::product::{copy, downloadable, listing, product_video, repository, types};
use crate::support::core::config::display;
use crate::support::core::rules::{Decimal, Regex, Slug};
use crate::support::core::{self, clean_content, media_file_name};
use crate::support::routes;
use crate::support::translator::{self, trans};

/// `Flat::LENGTH_LIMITED_ATTRIBUTES`: the values the product listing holds in 255 characters.
const LENGTH_LIMITED_ATTRIBUTES: [&str; 4] = ["name", "product_number", "sku", "url_key"];

/// The files a product form uploads, by input name (`images.files.image_0`), collected as their
/// rules check them.
#[laravel::once]
async fn product_uploads() -> Arc<Mutex<Vec<(String, UploadedFile)>>> {
    Arc::new(Mutex::new(Vec::new()))
}

/// Records an upload the form's rules checked.
async fn record_upload(field: &Field<'_>) {
    if let Some(file) = field.value.and_then(InputValue::as_file) {
        product_uploads()
            .await
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((field.name.to_owned(), file.clone()));
    }
}

/// The uploads the form's rules collected, read for the repositories.
async fn uploads() -> laravel::Result<Vec<(String, Attachment)>> {
    let uploads = product_uploads()
        .await
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    let mut attachments = Vec::new();

    for (name, file) in uploads {
        attachments.push((
            name,
            Attachment::from_data(file.bytes().await?, file.client_name().to_owned()),
        ));
    }

    Ok(attachments)
}

/// `admin.catalog.products.index`.
pub async fn index(request: Request) -> laravel::Result<Response> {
    if request.ajax() {
        return datagrid(ProductDataGrid::data_grid(&request_all()).await?).await;
    }

    let families: Vec<Value> = AttributeFamily::query()
        .order_by(AttributeFamily::id)
        .get()
        .await?
        .into_iter()
        .map(|family| serde_json::to_value(family).unwrap_or_default())
        .collect();

    let stock_on_children_types: Vec<&str> = types::PRODUCT_TYPES
        .into_iter()
        .filter(|product_type| types::is_composite(product_type))
        .collect();

    let stock_disabled_types: Vec<&str> = types::PRODUCT_TYPES
        .into_iter()
        .filter(|product_type| !types::is_composite(product_type) && !types::is_inventory_manageable(product_type))
        .collect();

    Ok(crate::admin_ui::page(
        "admin.catalog.products.index",
        json!({
            "families": families,
            "stockOnChildrenTypes": as_js_array(&stock_on_children_types),
            "stockDisabledTypes": as_js_array(&stock_disabled_types),
        }),
    )
    .into_response())
}

/// `$asJsArray($types)`: the type keys as a JavaScript array literal.
fn as_js_array(types: &[&str]) -> String {
    format!("['{}']", types.join("', '"))
}

/// The store request: `type`, `attribute_family_id`, `sku`, and the super attributes of a
/// configurable.
#[laravel::input]
pub struct StoreProduct {
    #[validate(required)]
    r#type: Option<String>,
    #[validate(required)]
    attribute_family_id: Option<Value>,
    #[validate(required, max_length(255), unique("products", "sku"), Slug)]
    sku: Option<String>,
    super_attributes: Option<Value>,
}

impl ValidatesRequest for StoreProduct {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut rules = rules.field("super_attributes", [Rule::custom(ArrayMinOne)]);

        if let Some(Value::Object(super_attributes)) = request_all().get("super_attributes") {
            for code in super_attributes.keys() {
                rules = rules.field(format!("super_attributes.{code}"), [Rule::custom(ArrayMinOne)]);
            }
        }

        Ok(rules)
    }
}

/// Laravel's `array|min:1`.
struct ArrayMinOne;

impl ValidationRule for ArrayMinOne {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            None => Ok(()),
            Some(Submitted::Array(items)) if !items.is_empty() => Ok(()),
            Some(Submitted::Object(items)) if !items.is_empty() => Ok(()),
            Some(Submitted::Array(_) | Submitted::Object(_)) => {
                Err(field.reject(trans("validation.min.array", &[("min", "1")])))
            }
            Some(_) => Err(field.reject(trans("validation.array", &[]))),
        }
    }
}

/// `admin.catalog.products.store`: a configurable posted without super attributes answers the
/// family's configurable attributes to choose them from.
pub async fn store(session: Session, Valid(_form): Valid<StoreProduct>) -> laravel::Result<Response> {
    let input = request_all();
    let product_type = input.get("type").map(display).unwrap_or_default();

    if types::has_variants(&product_type) && !input.contains_key("super_attributes") {
        let family_id = input
            .get("attribute_family_id")
            .and_then(to_number)
            .map(|id| id as u32)
            .unwrap_or_default();

        let family = AttributeFamily::find_or_fail(family_id).await?;

        let mut attributes = Vec::new();

        for attribute in configurable_attributes(family.id).await? {
            attributes.push(attribute_resource(&attribute).await?);
        }

        return Ok(Json(json!({ "data": { "attributes": attributes } })).into_response());
    }

    ProductCreating {}.dispatch().await?;

    let data: Map<String, Value> = ["type", "attribute_family_id", "sku", "super_attributes", "family"]
        .into_iter()
        .filter_map(|key| input.get(key).map(|value| (key.to_owned(), value.clone())))
        .collect();

    let product = repository::create(&Value::Object(data)).await?;

    ProductCreated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    session.flash("success", trans("admin::app.catalog.products.create-success", &[]));

    Ok(Json(json!({
        "data": {
            "redirect_url": routes::url("admin.catalog.products.edit", vec![product.id.to_string().into()])?,
        },
    }))
    .into_response())
}

/// Port of `Webkul\Admin\Http\Resources\AttributeResource`.
async fn attribute_resource(attribute: &Attribute) -> laravel::Result<Value> {
    let locale = translator::locale();

    let options: Vec<(u32, Option<String>, Option<String>)> = db::table("attribute_options")
        .left_join(
            "attribute_option_translations",
            col("attribute_option_translations.attribute_option_id").eq(col("attribute_options.id"))
                & col("attribute_option_translations.locale").eq(locale.as_str()),
        )
        .filter(col("attribute_options.attribute_id").eq(attribute.id))
        .select([
            "attribute_options.id",
            "attribute_option_translations.label",
            "attribute_options.admin_name",
        ])
        .order_by("attribute_options.sort_order")
        .order_by("attribute_options.id")
        .get()
        .await?;

    Ok(json!({
        "id": attribute.id,
        "code": attribute.code,
        "type": attribute.r#type,
        "name": attribute.admin_name,
        "options": options
            .into_iter()
            .map(|(id, label, admin_name)| json!({ "id": id, "name": label.or(admin_name) }))
            .collect::<Vec<_>>(),
    }))
}

/// `ProductForm`: the product's own rules, its type's, and those of each attribute it edits.
#[laravel::input]
pub struct ProductForm {}

impl ValidatesRequest for ProductForm {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let id = route_id(request);
        let product = Product::find_or_fail(id).await?;
        let input = request_all();

        let current_rma_rule_id = to_number(&product.attribute_value("rma_rule_id").await?).map(|id| id as u32);

        let mut rules = type_validation_rules(&product, &input, rules).await?;
        let mut ruled: Vec<String> = Vec::new();

        rules = rules
            .field(
                "sku",
                (
                    Rule::required(),
                    Rule::max_length(255),
                    Rule::unique(Product::sku).ignore(id),
                    Rule::custom(Slug),
                ),
            )
            .field(
                "url_key",
                (
                    Rule::required(),
                    Rule::max_length(255),
                    Rule::custom(ProductCategoryUniqueSlug::new(Some("products"), Some(id))),
                ),
            )
            .field("special_price_from", [Rule::custom(Date)])
            .field(
                "special_price_to",
                (Rule::custom(Date), Rule::custom(AfterOrEqual("special_price_from"))),
            )
            .field("special_price", (Rule::custom(Decimal), Rule::lt("price")))
            .field(
                "rma_rule_id",
                [Rule::custom(RmaRuleExists {
                    current: current_rma_rule_id,
                })],
            );
        ruled.extend(
            [
                "sku",
                "url_key",
                "special_price_from",
                "special_price_to",
                "special_price",
                "rma_rule_id",
            ]
            .map(str::to_owned),
        );

        for field in ["visible_individually", "status", "guest_checkout", "new", "featured"] {
            rules = rules.field(field, [Rule::custom(SometimesRequiredBoolean)]);
            ruled.push(field.to_owned());
        }

        rules = media_rules(rules, &input, "");

        for attribute in types::editable_attributes(&product).await? {
            if matches!(attribute.code.as_str(), "sku" | "url_key") || attribute.r#type == "boolean" {
                continue;
            }

            let code = attribute.code.clone();

            let is_media = matches!(attribute.r#type.as_str(), "image" | "file");

            if !ruled.contains(&code) && attribute.is_required {
                rules = if is_media {
                    rules.field(
                        code.as_str(),
                        [Rule::custom(RequiredMedia {
                            stored: !is_empty(&product.attribute_value(&code).await?),
                        })],
                    )
                } else {
                    rules.field(code.as_str(), [Rule::required()])
                };
            }

            if LENGTH_LIMITED_ATTRIBUTES.contains(&code.as_str()) {
                rules = rules.field(code.as_str(), [Rule::custom(MaxText(255))]);
            }

            if attribute.r#type == "text"
                && let Some(validation) = attribute
                    .validation
                    .as_deref()
                    .filter(|validation| !validation.is_empty())
            {
                rules = match validation {
                    "decimal" => rules.field(code.as_str(), [Rule::custom(Decimal)]),
                    "regex" => match attribute.regex.as_deref() {
                        Some(pattern) if Regex::is_usable(&json!(pattern)) => {
                            rules.field(code.as_str(), [Rule::custom(PatternRule(pattern.to_owned()))])
                        }
                        _ => rules,
                    },
                    other => rules.field(code.as_str(), [Rule::custom(NamedRule(other.to_owned()))]),
                };
            }

            if attribute.r#type == "price" {
                rules = rules.field(code.as_str(), [Rule::custom(Decimal)]);
            }

            if is_media {
                rules = rules.field(
                    code.as_str(),
                    [Rule::custom(AttributeUpload {
                        image: attribute.r#type == "image",
                    })],
                );
            }

            if attribute.is_unique {
                rules = rules.field(
                    code.as_str(),
                    [Rule::custom(UniqueValue {
                        product_id: id,
                        attribute: attribute.clone(),
                    })],
                );
            }

            ruled.push(code);
        }

        Ok(rules
            .label("images.files", trans("admin::app.components.media.images.image", &[]))
            .label("videos.files", trans("admin::app.components.media.videos.video", &[])))
    }
}

/// The `{id}` of the product route.
fn route_id(request: &Request) -> u32 {
    request
        .current_route()
        .and_then(|route| route.param("id"))
        .and_then(|id| id.parse::<u32>().ok())
        .unwrap_or_default()
}

/// `required` of an image or file attribute, which a stored file satisfies when the form sends
/// no fresh one (`keepsStoredMedia`).
struct RequiredMedia {
    stored: bool,
}

impl ValidationRule for RequiredMedia {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            Some(Submitted::File(_)) => Ok(()),
            _ if self.stored => Ok(()),
            None | Some(Submitted::Null) => Err(field.reject(trans("validation.required", &[]))),
            Some(Submitted::String(text)) if text.trim().is_empty() => {
                Err(field.reject(trans("validation.required", &[])))
            }
            _ => Ok(()),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// `getTypeValidationRules()` of the product's type.
async fn type_validation_rules(product: &Product, input: &Map<String, Value>, rules: Rules) -> laravel::Result<Rules> {
    let mut rules = rules;

    match product.r#type.as_str() {
        "simple" | "virtual" => {
            rules = rules.field(
                "customizable_options",
                [Rule::custom(Customizable {
                    customizable: is_customizable(product).await?,
                })],
            );
        }
        "configurable" => {
            let children_ids: Vec<u32> = Product::query()
                .filter(Product::parent_id.eq(product.id))
                .order_by(Product::id)
                .get()
                .await?
                .into_iter()
                .map(|variant| variant.id)
                .collect();

            for key in object_keys(input.get("variants")) {
                rules = rules
                    .field(format!("variants.{key}.name"), [Rule::required()])
                    .field(
                        format!("variants.{key}.sku"),
                        (
                            Rule::required(),
                            Rule::custom(ConfigurableUniqueSku::new(children_ids.clone())),
                        ),
                    )
                    .field(format!("variants.{key}.price"), [Rule::required()])
                    .field(format!("variants.{key}.weight"), [Rule::required()])
                    .label(
                        format!("variants.{key}.sku"),
                        trans("admin::app.catalog.products.index.datagrid.sku", &[]),
                    );

                rules = media_rules(rules, input, &format!("variants.{key}."));
            }
        }
        "downloadable" => {
            // The `required_if:type,==,file` rules of a link's file and url read the top-level
            // `type`, which the update form never sends, so they never apply.
            for key in object_keys(input.get("downloadable_links")) {
                let prefix = format!("downloadable_links.{key}");

                rules = rules
                    .field(format!("{prefix}.type"), [Rule::required()])
                    .field(format!("{prefix}.downloads"), [Rule::required()])
                    .field(format!("{prefix}.sort_order"), [Rule::required()]);
            }
        }
        "bundle" => {
            rules = rules.field("bundle_options", [Rule::custom(BundleOptionsSimple)]);
        }
        _ => {}
    }

    Ok(rules)
}

/// The keys of a posted object or list.
fn object_keys(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::Object(entries)) => entries.keys().cloned().collect(),
        Some(Value::Array(entries)) => (0..entries.len()).map(|index| index.to_string()).collect(),
        _ => Vec::new(),
    }
}

/// The rules of the images and videos the form posts, under `prefix` for a variant's.
fn media_rules(rules: Rules, input: &Map<String, Value>, prefix: &str) -> Rules {
    let images = format!("{prefix}images.files");
    let videos = format!("{prefix}videos.files");

    let mut rules = rules.each_value(images.as_str(), [Rule::custom(ProductImage)]);

    // The variant drawer posts new images as `files[]`: alone they make a list, which the input
    // copy leaves out as it holds no files, while kept images make the files a keyed object.
    let (parent, last) = images.rsplit_once('.').unwrap_or(("", images.as_str()));
    let submitted = parent
        .split('.')
        .filter(|key| !key.is_empty())
        .try_fold(input, |map, key| map.get(key).and_then(Value::as_object))
        .and_then(|files| files.get(last));

    if prefix.is_empty() || matches!(submitted, Some(Value::Object(_))) {
        rules = rules.keyed(images.as_str());
    }

    rules = rules.item_label(images.as_str(), trans("admin::app.components.media.images.image", &[]));

    if prefix.is_empty() {
        rules = rules
            .each_value(videos.as_str(), [Rule::custom(ProductVideo)])
            .keyed(videos.as_str())
            .item_label(videos.as_str(), trans("admin::app.components.media.videos.video", &[]));

        for (media, meta_fields) in [("images", vec!["alt_text", "file_name"]), ("videos", vec!["file_name"])] {
            for key in object_keys(input.get(media).and_then(|media| media.get("meta"))) {
                for meta_field in &meta_fields {
                    let (max, label) = if *meta_field == "alt_text" {
                        (255, "admin::app.components.media.images.seo.alt-text")
                    } else {
                        (
                            media_file_name::MAX_LENGTH,
                            "admin::app.components.media.images.seo.file-name",
                        )
                    };

                    let name = format!("{media}.meta.{key}.{meta_field}");

                    rules = rules
                        .field(name.as_str(), [Rule::custom(MaxText(max))])
                        .label(name, trans(label, &[]));
                }
            }

            for key in object_keys(input.get(media).and_then(|media| media.get("positions"))) {
                rules = rules.field(format!("{media}.positions.{key}"), [Rule::custom(Integer)]);
            }
        }
    }

    rules
}

/// `images.files.*`: `nullable|mimes:bmp,jpeg,jpg,png,webp`, required for a new `image_*` entry.
struct ProductImage;

impl ValidationRule for ProductImage {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let key = field.name.rsplit('.').next().unwrap_or_default();

        match field.value.map(Submitted::of) {
            Some(Submitted::File(_)) => {
                Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]).validate(field).await?;
                record_upload(field).await;

                Ok(())
            }
            None | Some(Submitted::Null) if !key.contains("image_") => Ok(()),
            Some(Submitted::String(text)) if text.is_empty() && !key.contains("image_") => Ok(()),
            None | Some(Submitted::Null) | Some(Submitted::String(_)) if key.contains("image_") => {
                Err(field.reject(trans("validation.required", &[])))
            }
            _ => Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]).validate(field).await,
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// `videos.files.*`: a video of an allowed type, within the configured size.
struct ProductVideo;

impl ValidationRule for ProductVideo {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(file) = field.value.and_then(InputValue::as_file) else {
            return match field.value.map(Submitted::of) {
                None | Some(Submitted::Null) => Ok(()),
                Some(Submitted::String(text)) if text.is_empty() => Ok(()),
                _ => Err(not_a_video(field)),
            };
        };

        let mut allowed = vec!["application/octet-stream".to_owned()];
        allowed.extend(product_video::allowed_mime_types());

        let detected = detected_mime_type(file).await.map_err(|_| not_a_video(field))?;

        if !allowed.contains(&detected) {
            return Err(not_a_video(field));
        }

        let max = product_video::max_upload_size();

        if file.size() > u64::from(max) * 1024 {
            return Err(field.reject(trans(
                "admin::app.catalog.products.edit.videos.error",
                &[("max", &max.to_string())],
            )));
        }

        record_upload(field).await;

        Ok(())
    }
}

/// `admin::app.components.media.videos.not-allowed-error`.
fn not_a_video(field: &Field<'_>) -> RuleError {
    field.reject(trans(
        "admin::app.components.media.videos.not-allowed-error",
        &[("types", &product_video::allowed_extensions().join(", "))],
    ))
}

/// An image or file attribute's upload (`hasFile`): `mimes:bmp,jpeg,jpg,png,webp` for an image,
/// `file` otherwise, within the configured size.
struct AttributeUpload {
    image: bool,
}

impl ValidationRule for AttributeUpload {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(file) = field.value.and_then(InputValue::as_file) else {
            return Ok(());
        };

        if self.image {
            Mimes(&["bmp", "jpeg", "jpg", "png", "webp"]).validate(field).await?;
        }

        let key = if self.image {
            "catalog.products.attribute.image_attribute_upload_size"
        } else {
            "catalog.products.attribute.file_attribute_upload_size"
        };

        let configured = core::current().config_data(key);
        let max = to_number(&configured).filter(|max| *max > 0.0).unwrap_or(2048.0);

        if file.size() as f64 > max * 1024.0 {
            let max = display(&json!(max as u64));

            return Err(field.reject(trans("validation.max.file", &[("max", &max)])));
        }

        record_upload(field).await;

        Ok(())
    }
}

/// The unique-value closure of an attribute marked unique.
struct UniqueValue {
    product_id: u32,
    attribute: Attribute,
}

impl ValidationRule for UniqueValue {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let value = match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) => json!(text),
            Some(Submitted::Number(number)) => json!(number.as_str()),
            Some(Submitted::Bool(flag)) => json!(flag),
            _ => Value::Null,
        };

        let taken = db::table("product_attribute_values")
            .filter(col(self.attribute.column_name()).eq(crate::product::data::sql_value(&value)))
            .filter(col("attribute_id").eq(self.attribute.id))
            .filter(col("product_id").ne(self.product_id))
            .exists()
            .await
            .unwrap_or(false);

        if taken {
            return Err(field.reject(trans(
                "admin::app.catalog.products.index.already-taken",
                &[("name", ":attribute")],
            )));
        }

        Ok(())
    }
}

/// `sometimes|required|in:0,1`.
struct SometimesRequiredBoolean;

impl ValidationRule for SometimesRequiredBoolean {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let text = match field.value.map(Submitted::of) {
            None => return Ok(()),
            Some(Submitted::Null) => return Err(field.reject(trans("validation.required", &[]))),
            Some(Submitted::String(text)) if text.trim().is_empty() => {
                return Err(field.reject(trans("validation.required", &[])));
            }
            Some(Submitted::String(text)) => text.to_owned(),
            Some(Submitted::Number(number)) => number.as_str().to_owned(),
            Some(Submitted::Bool(flag)) => if flag { "1" } else { "" }.to_owned(),
            Some(_) => String::new(),
        };

        if matches!(text.as_str(), "0" | "1") {
            Ok(())
        } else {
            Err(field.reject(trans("validation.in", &[])))
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// Laravel's `integer`.
struct Integer;

impl ValidationRule for Integer {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let valid = match field.value.map(Submitted::of) {
            Some(Submitted::Number(number)) => number.as_str().parse::<i64>().is_ok(),
            Some(Submitted::String(text)) => text.trim().parse::<i64>().is_ok(),
            _ => true,
        };

        if valid {
            Ok(())
        } else {
            Err(field.reject(trans("validation.integer", &[])))
        }
    }
}

/// Laravel's `date`.
struct Date;

impl ValidationRule for Date {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) if crate::support::php::parse_date(text).is_some() => Ok(()),
            Some(Submitted::String(_) | Submitted::Number(_) | Submitted::Bool(_)) => {
                Err(field.reject(trans("validation.date", &[])))
            }
            _ => Ok(()),
        }
    }
}

/// Laravel's `after_or_equal:other`: passes when the other date is missing, as PHP compares a
/// timestamp with `false`.
struct AfterOrEqual(&'static str);

impl ValidationRule for AfterOrEqual {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let date = |value: Option<&InputValue>| match value.map(Submitted::of) {
            Some(Submitted::String(text)) => crate::support::php::parse_date(text),
            _ => None,
        };

        match (date(field.value), date(field.get(self.0))) {
            (Some(value), Some(other)) if value < other => Err(field.reject(trans(
                "validation.after_or_equal",
                &[("date", &field.other_label(self.0))],
            ))),
            _ => Ok(()),
        }
    }
}

/// `rma_rule_id`: an active RMA rule, or the one the product already has.
struct RmaRuleExists {
    current: Option<u32>,
}

impl ValidationRule for RmaRuleExists {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let id = match field.value.map(Submitted::of) {
            Some(Submitted::Number(number)) => number.as_str().to_owned(),
            // `nullable`: Laravel's middleware turns an empty field into null before validation.
            Some(Submitted::String(text)) if !text.trim().is_empty() => text.to_owned(),
            _ => return Ok(()),
        };

        let mut allowed = col("status").eq(true);

        if let Some(current) = self.current {
            allowed |= col("id").eq(current);
        }

        let exists = db::table("rma_rules")
            .filter(col("id").eq(id))
            .filter(allowed)
            .exists()
            .await
            .unwrap_or(false);

        if exists {
            Ok(())
        } else {
            Err(field.reject(trans("validation.exists", &[])))
        }
    }
}

/// A text attribute's `regex:` validation.
struct PatternRule(String);

impl ValidationRule for PatternRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(text) = field.value.and_then(InputValue::as_str) else {
            return Ok(());
        };

        match crate::support::core::rules::compile_delimited(&self.0) {
            Some(pattern) if pattern.is_match(text) => Ok(()),
            _ => Err(field.reject(trans("validation.regex", &[]))),
        }
    }
}

/// A text attribute's validation named after a Laravel rule (`numeric`, `email`, `url`).
struct NamedRule(String);

impl ValidationRule for NamedRule {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let text = match field.value.map(Submitted::of) {
            Some(Submitted::String(text)) => text.to_owned(),
            Some(Submitted::Number(number)) => number.as_str().to_owned(),
            _ => return Ok(()),
        };

        let valid = match self.0.as_str() {
            "numeric" => text.trim().parse::<f64>().is_ok(),
            "email" => text.contains('@') && !text.starts_with('@') && !text.ends_with('@'),
            "url" => text
                .split_once("://")
                .is_some_and(|(scheme, rest)| !scheme.is_empty() && !rest.is_empty()),
            _ => true,
        };

        if valid {
            Ok(())
        } else {
            Err(field.reject(trans(&format!("validation.{}", self.0), &[])))
        }
    }
}

/// `customizable_options` of a simple or virtual product: `array`, and only when the product
/// may be customized.
struct Customizable {
    customizable: bool,
}

impl ValidationRule for Customizable {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if !field.value.is_some_and(|value| value.is_array() || value.is_object()) {
            return Err(field.reject(trans("validation.array", &[])));
        }

        if !self.customizable {
            return Err(field.reject(trans(
                "admin::app.catalog.products.edit.types.simple.customizable-options.validations.associated-product",
                &[],
            )));
        }

        Ok(())
    }
}

/// `Simple::isCustomizable`: neither a variant nor part of a grouped or bundle product.
pub(super) async fn is_customizable(product: &Product) -> laravel::Result<bool> {
    if product.parent_id.is_some() {
        return Ok(false);
    }

    let grouped = db::table("product_grouped_products")
        .filter(col("associated_product_id").eq(product.id))
        .exists()
        .await?;

    let bundled = db::table("product_bundle_option_products")
        .filter(col("product_id").eq(product.id))
        .exists()
        .await?;

    Ok(!grouped && !bundled)
}

/// `bundle_options`: every product of the options is a simple product.
struct BundleOptionsSimple;

impl ValidationRule for BundleOptionsSimple {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let options: Vec<&InputValue> = match field.value.map(Submitted::of) {
            Some(Submitted::Array(options)) => options.iter().collect(),
            Some(Submitted::Object(options)) => options.values().collect(),
            _ => Vec::new(),
        };

        let product_ids: Vec<String> = options
            .into_iter()
            .filter_map(|option| option.as_object().and_then(|option| option.get("products")))
            .flat_map(|products| match Submitted::of(products) {
                Submitted::Array(products) => products.iter().collect::<Vec<_>>(),
                Submitted::Object(products) => products.values().collect(),
                _ => Vec::new(),
            })
            .filter_map(|product| product.as_object().and_then(|product| product.get("product_id")))
            .map(|product_id| match Submitted::of(product_id) {
                Submitted::Number(number) => number.as_str().to_owned(),
                Submitted::String(text) => text.to_owned(),
                _ => String::new(),
            })
            .collect();

        if product_ids.is_empty() {
            return Ok(());
        }

        let not_simple = db::table("products")
            .filter(col("id").is_in(product_ids.as_slice()))
            .filter(col("type").ne("simple"))
            .exists()
            .await
            .map_err(|_| field.reject(trans("product::app.checkout.cart.selected-products-simple", &[])))?;

        if not_simple {
            return Err(field.reject(trans("product::app.checkout.cart.selected-products-simple", &[])));
        }

        Ok(())
    }
}

/// `admin.catalog.products.edit`.
pub async fn edit(Params(id): Params<u32>) -> laravel::Result<Response> {
    let product = Product::find_or_fail(id).await?;

    let mut data = product_edit::view_data(&product).await?;
    use crate::admin_ui::{section_admin, sections};
    let extensions = match crate::support::core::try_current().and_then(|core| section_admin(&core)) {
        Some(admin) => {
            let context = sections::ProductContext { product_id: id, admin };
            sections::resolve(sections::PRODUCT_EDIT_DETAILS, &context, |key| context.admin.can(key)).await?
        }
        None => Vec::new(),
    };
    data["sections"] = serde_json::to_value(extensions)?;
    Ok(crate::admin_ui::page("admin.catalog.products.edit", data).into_response())
}

/// `admin.catalog.products.sync`: asks the products datagrid to sync.
pub async fn sync() -> laravel::Result<Redirect> {
    ProductsDatagridSync { sync: true }.dispatch().await?;

    routes::redirect("admin.catalog.products.index")
}

/// `prepareForValidation`: a locale the channel being edited has.
async fn resolve_locale(input: &mut Map<String, Value>) -> laravel::Result<()> {
    let core = core::load().await?;

    let channel_code = input
        .get("channel")
        .filter(|channel| !is_empty(channel))
        .map(display)
        .or_else(|| core.default_channel().map(|channel| channel.code.clone()));

    let Some(channel) = core
        .all_channels()
        .iter()
        .find(|channel| Some(&channel.code) == channel_code.as_ref())
    else {
        return Ok(());
    };

    if let Some(locale) = input.get("locale").filter(|locale| !is_empty(locale)).map(display) {
        input.insert("locale".to_owned(), json!(core.resolve_locale_code(channel, &locale)));
    }

    Ok(())
}

/// `admin.catalog.products.update`.
pub async fn update(
    session: Session,
    Params(id): Params<u32>,
    Valid(_form): Valid<ProductForm>,
) -> laravel::Result<Redirect> {
    let product = Product::find_or_fail(id).await?;

    let mut data = request_all();
    resolve_locale(&mut data).await?;

    for attribute in types::editable_attributes(&product).await? {
        if attribute.r#type == "textarea"
            && attribute.enable_wysiwyg
            && let Some(value) = data.get(&attribute.code).filter(|value| !value.is_null())
        {
            let cleaned = clean_content(&display(value));
            data.insert(attribute.code.clone(), json!(cleaned));
        }
    }

    ProductUpdating { id }.dispatch().await?;

    let product = repository::update_with(Value::Object(data), id, &[], &uploads().await?).await?;

    ProductUpdated { product }.dispatch().await?;

    session.flash("success", trans("admin::app.catalog.products.update-success", &[]));

    routes::redirect("admin.catalog.products.index")
}

/// `InventoryRequest`.
#[laravel::input]
pub struct InventoryRequest {
    #[validate(required)]
    inventories: Option<Value>,
}

impl ValidatesRequest for InventoryRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let mut rules = rules.field("inventories", [Rule::custom(ArrayMinOne)]);

        for key in object_keys(request_all().get("inventories")) {
            let name = format!("inventories.{key}");

            rules = rules.field(name.as_str(), (Rule::required(), Rule::custom(NonNegativeNumber)));
        }

        Ok(rules)
    }
}

/// `inventories.*`: `numeric|min:0`.
struct NonNegativeNumber;

impl ValidationRule for NonNegativeNumber {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let number = match field.value.map(Submitted::of) {
            Some(Submitted::Number(number)) => number.as_str().parse::<f64>().ok(),
            Some(Submitted::String(text)) => text.trim().parse::<f64>().ok(),
            _ => None,
        };

        match number {
            Some(number) if number >= 0.0 => Ok(()),
            Some(_) => Err(field.reject(trans("admin::app.catalog.products.validations.quantity-min-zero", &[]))),
            None => Err(field.reject(trans("validation.numeric", &[]))),
        }
    }
}

/// `admin.catalog.products.update_inventories`.
pub async fn update_inventories(
    Params(id): Params<u32>,
    Valid(_form): Valid<InventoryRequest>,
) -> laravel::Result<Json<Value>> {
    let product = Product::find_or_fail(id).await?;

    ProductUpdating { id }.dispatch().await?;

    repository::save_inventories(&Value::Object(request_all()), &product).await?;

    ProductUpdated {
        product: product.clone(),
    }
    .dispatch()
    .await?;

    let updated_total: Option<i64> = db::table("product_inventories")
        .filter(col("product_id").eq(product.id))
        .sum("qty")
        .await?;

    Ok(Json(json!({
        "message": trans("admin::app.catalog.products.saved-inventory-message", &[]),
        "updatedTotal": updated_total.unwrap_or_default(),
    })))
}

/// The upload of a downloadable link or sample.
#[laravel::input]
pub struct DownloadableUpload {
    file: Option<UploadedFile>,
    sample_file: Option<UploadedFile>,
}

impl ValidatesRequest for DownloadableUpload {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }
}

/// `admin.catalog.products.upload_link`.
pub async fn upload_link(
    Params(id): Params<u32>,
    Valid(form): Valid<DownloadableUpload>,
) -> laravel::Result<Json<Value>> {
    let mut uploads = Vec::new();

    if let Some(file) = &form.file {
        uploads.push(("file", file));
    }

    if let Some(file) = &form.sample_file {
        uploads.push(("sample_file", file));
    }

    Ok(Json(downloadable::upload_link(&uploads, id).await?))
}

/// `admin.catalog.products.upload_sample`.
pub async fn upload_sample(
    Params(id): Params<u32>,
    Valid(form): Valid<DownloadableUpload>,
) -> laravel::Result<Json<Value>> {
    Ok(Json(downloadable::upload_sample(form.file.as_ref(), id).await?))
}

/// `admin.catalog.products.copy`: a failure is flashed and the listing shown again.
pub async fn copy(session: Session, Params(id): Params<u32>) -> laravel::Result<Response> {
    let copied = async {
        ProductCreating {}.dispatch().await?;

        let product = copy::copy(id).await?;

        ProductCreated { product }.dispatch().await
    }
    .await;

    if let Err(error) = copied {
        session.flash("error", error.to_string());

        return Ok(routes::redirect("admin.catalog.products.index")?.into_response());
    }

    Ok(Json(json!({ "message": trans("admin::app.catalog.products.product-copied", &[]) })).into_response())
}

fn message(status: StatusCode, message: String) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

/// Deletes the product between its events.
async fn delete(id: u32) -> laravel::Result<()> {
    ProductDeleting { product_id: id }.dispatch().await?;

    repository::delete(id).await?;

    ProductDeleted { product_id: id }.dispatch().await
}

/// `admin.catalog.products.delete`.
pub async fn destroy(Params(id): Params<u32>) -> laravel::Result<Response> {
    match delete(id).await {
        Ok(()) => Ok(message(
            StatusCode::OK,
            trans("admin::app.catalog.products.delete-success", &[]),
        )),
        Err(error) => {
            tracing::error!("{error}");

            Ok(message(
                StatusCode::INTERNAL_SERVER_ERROR,
                trans("admin::app.catalog.products.delete-failed", &[]),
            ))
        }
    }
}

/// `admin.catalog.products.mass_delete`: the products already gone are skipped.
pub async fn mass_destroy(Valid(form): Valid<MassDestroyRequest>) -> laravel::Result<Response> {
    for id in form.indices {
        if Product::find(id).await?.is_none() {
            continue;
        }

        if let Err(error) = delete(id).await {
            return Ok(message(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()));
        }
    }

    Ok(message(
        StatusCode::OK,
        trans("admin::app.catalog.products.index.datagrid.mass-delete-success", &[]),
    ))
}

/// `admin.catalog.products.mass_update`: the status of each product.
pub async fn mass_update(Valid(form): Valid<MassUpdateRequest>) -> laravel::Result<Response> {
    for id in form.indices {
        ProductUpdating { id }.dispatch().await?;

        let product = repository::update_with(json!({ "status": form.value }), id, &["status"], &[]).await?;

        ProductUpdated { product }.dispatch().await?;
    }

    Ok(message(
        StatusCode::OK,
        trans("admin::app.catalog.products.index.datagrid.mass-update-success", &[]),
    ))
}

/// `admin.catalog.products.search`: the products whose name holds the query, newest first, in
/// the customer's channel when one is given.
pub async fn search() -> laravel::Result<Json<Value>> {
    let input = request_all();
    let query = input.get("query").map(display).unwrap_or_default();

    if query.trim().is_empty() {
        return Ok(Json(json!({ "data": [] })));
    }

    let channel_id: Option<u32> = match input.get("customer_id").and_then(to_number) {
        Some(customer_id) => db::table("customers")
            .filter(col("id").eq(customer_id as u64))
            .value::<Option<u32>>("channel_id")
            .await?
            .flatten(),
        None => None,
    };

    let mut params = Map::new();
    params.insert("name".to_owned(), json!(query));
    params.insert("sort".to_owned(), json!("created_at"));
    params.insert("order".to_owned(), json!("desc"));
    params.insert("channel_id".to_owned(), json!(channel_id));

    for key in ["type", "exclude_customizable_products"] {
        if let Some(value) = input.get(key) {
            params.insert(key.to_owned(), value.clone());
        }
    }

    // `setSearchContext(SearchContextEnum::ADMIN)->getAll($params)`.
    let products = match admin_engine().await? {
        SearchEngine::Database => repository::search_from_database(&params).await?,
        _ => listing::search_from_external_engine(params).await?.products,
    };

    let mut data = Vec::new();

    for product in products {
        data.push(product_resource(&product).await?);
    }

    Ok(Json(json!({ "data": data })))
}

/// Port of `Webkul\Admin\Http\Resources\ProductResource`.
pub async fn product_resource(product: &Product) -> laravel::Result<Value> {
    let core = core::load().await?;
    let price = product.attribute_value("price").await?;

    let images: Vec<Value> = db::table("product_images")
        .filter(col("product_id").eq(product.id))
        .order_by("position")
        .order_by("id")
        .select(["id", "type", "path", "product_id", "position"])
        .get::<(u32, Option<String>, String, u32, Option<u32>)>()
        .await?
        .into_iter()
        .map(|(id, r#type, path, product_id, position)| {
            json!({
                "id": id,
                "type": r#type,
                "path": path,
                "product_id": product_id,
                "position": position,
                "url": crate::support::storage::url(&path),
                "file_name": media_file_name::file_name(&path),
            })
        })
        .collect();

    let inventories: Vec<(u32, i64, u32, u32, Option<u32>)> = db::table("product_inventories")
        .filter(col("product_id").eq(product.id))
        .select(["id", "qty", "product_id", "inventory_source_id", "vendor_id"])
        .order_by("id")
        .get()
        .await?;

    let qty_available = if types::is_stockable(&product.r#type) {
        json!(inventories.iter().map(|inventory| inventory.1).sum::<i64>())
    } else if product.r#type == "booking" {
        json!(booking_quantity(product).await?)
    } else {
        Value::Null
    };

    let type_instance = crate::product::type_instance::type_instance(product);

    Ok(json!({
        "id": product.id,
        "type": product.r#type,
        "sku": product.sku,
        "name": product.attribute_value("name").await?,
        "price": price,
        "formatted_price": core.format_base_price(to_number(&price)),
        "images": images,
        "inventories": inventories
            .into_iter()
            .map(|(id, qty, product_id, inventory_source_id, vendor_id)| json!({
                "id": id,
                "qty": qty,
                "product_id": product_id,
                "inventory_source_id": inventory_source_id,
                "vendor_id": vendor_id,
            }))
            .collect::<Vec<_>>(),
        "qty_available": qty_available,
        "is_options_required": !types::can_be_added_to_cart_without_options(&product.r#type),
        "is_saleable": type_instance.is_saleable().await?,
        "can_change_qty": types::show_quantity_box(&product.r#type),
    }))
}

/// `resolveAvailableQuantity()` of a booking product: its event tickets' quantity, else its own.
async fn booking_quantity(product: &Product) -> laravel::Result<i64> {
    let Some((booking_id, booking_type, qty)) = db::table("booking_products")
        .filter(col("product_id").eq(product.id))
        .select(["id", "type", "qty"])
        .order_by("id")
        .first::<(u32, String, Option<i64>)>()
        .await?
    else {
        return Ok(0);
    };

    if booking_type == "event" {
        let quantities: Vec<Option<i64>> = db::table("booking_product_event_tickets")
            .filter(col("booking_product_id").eq(booking_id))
            .pluck("qty")
            .await?;

        return Ok(quantities.into_iter().flatten().sum());
    }

    Ok(qty.unwrap_or_default())
}

/// `admin.catalog.products.file.download`: the stored file of an image or file attribute.
pub async fn download(Params((product_id, attribute_id)): Params<(u32, u32)>) -> laravel::Result<Response> {
    let path: Option<String> = db::table("product_attribute_values")
        .filter(col("product_id").eq(product_id))
        .filter(col("attribute_id").eq(attribute_id))
        .value::<Option<String>>("text_value")
        .await?
        .flatten();

    let path = path.ok_or_else(|| laravel::abort(404))?;

    Ok(laravel::storage::download(&path)?.into_response())
}
